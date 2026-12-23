package com.macang.client

import android.app.AlertDialog
import android.app.Dialog
import android.content.Context
import android.graphics.*
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.Drawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.*
import org.json.JSONObject

private val K_INK = 0xFF1B1916.toInt()
private val K_RED = 0xFFD3232A.toInt()
private val K_CREAM = 0xFFF6EFDE.toInt()
private val K_PAPER = 0xFFFCF7E9.toInt()
private val K_MUTED = 0xFF746A5C.toInt()
private val K_LINE = 0xFFE4D9C2.toInt()

private class KomiGridDrawable(private val bg: Int, private val line: Int) : Drawable() {
    private val p = Paint()
    private var tile: android.graphics.Bitmap? = null
    override fun draw(c: Canvas) {
        c.drawColor(bg)
        val step = (28f * c.density).toInt().coerceAtLeast(8)
        var bmp = tile
        if (bmp == null || bmp.width != step) {
            bmp = android.graphics.Bitmap.createBitmap(step, step, android.graphics.Bitmap.Config.ARGB_8888)
            val cc = Canvas(bmp); val pp = Paint(); pp.color = line; pp.strokeWidth = 1f
            cc.drawLine(0f, 0f, 0f, step.toFloat(), pp); cc.drawLine(0f, 0f, step.toFloat(), 0f, pp)
            tile = bmp
        }
        val shader = android.graphics.BitmapShader(bmp, android.graphics.Shader.TileMode.REPEAT, android.graphics.Shader.TileMode.REPEAT)
        p.shader = shader
        c.drawRect(0f, 0f, c.width.toFloat(), c.height.toFloat(), p)
    }
    override fun setAlpha(a: Int) {}
    override fun setColorFilter(cf: ColorFilter?) {}
    @Deprecated("Deprecated in Java") override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
}

private class KomiShadow(ctx: Context, var child: View, private val shadow: Int = 4) : ViewGroup(ctx) {
    init { addView(child); setWillNotDraw(false) }
    override fun onMeasure(ws: Int, hs: Int) {
        val sh = (shadow * resources.displayMetrics.density).toInt()
        val wm = MeasureSpec.getMode(ws); val w = MeasureSpec.getSize(ws)
        val hm = MeasureSpec.getMode(hs); val h = MeasureSpec.getSize(hs)
        if (wm == MeasureSpec.EXACTLY) {
            val ch = if (hm == MeasureSpec.EXACTLY) MeasureSpec.makeMeasureSpec((h - sh).coerceAtLeast(0), MeasureSpec.EXACTLY) else MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
            child.measure(MeasureSpec.makeMeasureSpec((w - sh).coerceAtLeast(0), MeasureSpec.EXACTLY), ch)
            setMeasuredDimension(w, if (hm == MeasureSpec.EXACTLY) h else child.measuredHeight + sh)
        } else {
            val cwSpec = if (wm == MeasureSpec.AT_MOST) MeasureSpec.makeMeasureSpec((w - sh).coerceAtLeast(0), MeasureSpec.AT_MOST) else MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
            val chSpec = if (hm == MeasureSpec.AT_MOST) MeasureSpec.makeMeasureSpec((h - sh).coerceAtLeast(0), MeasureSpec.AT_MOST) else MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
            child.measure(cwSpec, chSpec)
            setMeasuredDimension(child.measuredWidth + sh, child.measuredHeight + sh)
        }
    }
    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val sh = (shadow * resources.displayMetrics.density).toInt()
        child.layout(0, 0, width - sh, height - sh)
    }
    override fun onDraw(c: Canvas) {
        super.onDraw(c)
        val sh = (shadow * resources.displayMetrics.density).toInt()
        val p = Paint(Paint.ANTI_ALIAS_FLAG); p.color = K_INK
        c.drawRect(sh.toFloat(), sh.toFloat(), width.toFloat(), height.toFloat(), p)
    }
}

fun MainActivity.kt(zh: String, tw: String, en: String): String {
    val p = getSharedPreferences("komi_store", Context.MODE_PRIVATE).getString("lang", "zh")
    return when (p) { "tw" -> tw; "en" -> en; else -> zh }
}
private fun MainActivity.ksCard(c: Context, pad: Int = 12): LinearLayout = LinearLayout(c).apply {
    orientation = LinearLayout.VERTICAL; setPadding(dp(pad), dp(pad), dp(pad), dp(pad))
    background = GradientDrawable().apply { setColor(K_PAPER); cornerRadius = dp(1) * 1f; setStroke(dp(2), K_INK) }
}
private fun MainActivity.ksText(t: String, size: Float, color: Int = K_INK, bold: Boolean = true): TextView = TextView(this).apply {
    text = t; textSize = size; setTextColor(color); typeface = AppFonts.get(this@ksText, bold); includeFontPadding = false
}
private fun MainActivity.ksBtn(t: String, red: Boolean = false, small: Boolean = false): TextView = ksText(t, if (small) 12f else 14f, if (red) Color.WHITE else K_INK, true).apply {
    gravity = Gravity.CENTER; setPadding(dp(if (small) 9 else 14), dp(if (small) 5 else 9), dp(if (small) 9 else 14), dp(if (small) 5 else 9))
    background = GradientDrawable().apply { setColor(if (red) K_RED else K_PAPER); setStroke(dp(2), K_INK) }
}
private fun MainActivity.ksWrap(v: View): View = KomiShadow(this, v, 4)
fun MainActivity.ksPrefs() = getSharedPreferences("komi_store", Context.MODE_PRIVATE)
private fun MainActivity.ksBool(k: String, d: Boolean) = ksPrefs().getBoolean(k, d)
private fun MainActivity.ksSet(k: String, v: Boolean) { ksPrefs().edit().putBoolean(k, v).apply() }
fun MainActivity.ksStr(k: String, d: String) = ksPrefs().getString(k, d) ?: d
fun MainActivity.ksSetStr(k: String, v: String) { ksPrefs().edit().putString(k, v).apply() }
fun MainActivity.ksList(k: String): MutableList<String> = (ksPrefs().getString(k, "") ?: "").split("\n").filter { it.isNotBlank() }.toMutableList()
fun MainActivity.ksSaveList(k: String, v: List<String>) { ksPrefs().edit().putString(k, v.joinToString("\n")).apply() }
fun MainActivity.ksAddRecent(full: String) { if (full.isBlank()) return; val l = ksList("recent"); l.remove(full); l.add(0, full); ksSaveList("recent", l.take(30)) }
fun MainActivity.ksToggleFav(full: String) { val l = ksList("favs"); if (l.contains(full)) l.remove(full) else l.add(full); ksSaveList("favs", l) }

fun MainActivity.komiStoreView(s: Scr.Root, g: Int): View {
    val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackground(KomiGridDrawable(if (ksStr("paper", "day") == "night") 0xFF1C1A17.toInt() else K_CREAM, if (ksStr("paper", "day") == "night") 0xFF2B2822.toInt() else K_LINE)) }
    val tab = ksPrefs().getInt("tab", 0); val platform = ksStr("platform", "Android")
    fun ink() = if (ksStr("paper", "day") == "night") 0xFFF5EFE1.toInt() else K_INK
    when (tab) {
        0 -> root.addView(discoverHeader(platform))
        1 -> root.addView(simpleHeader(kt("排行榜", "排行榜", "Rankings"), platform))
        2 -> root.addView(libraryHeader())
        else -> root.addView(simpleTitle(kt("个人资料", "個人資料", "Profile")))
    }
    if (tab == 0) root.addView(categoryChips())
    if (tab == 1) root.addView(rankChips())
    val scroll = ScrollView(this).apply { isFillViewport = true }
    val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(18)) }
    scroll.addView(body); root.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f))
    when (tab) {
        0 -> loadStoreCards(body, g, if (ksStr("layout", "list") == "grid") 2 else 1)
        1 -> loadRankCards(body, g, if (ksStr("layout", "list") == "grid") 2 else 1)
        2 -> renderLibrary(body)
        else -> renderProfile(body)
    }
    root.addView(komiBottomNav(tab))
    return root
}

private fun MainActivity.ink() = if (ksStr("paper", "day") == "night") 0xFFF5EFE1.toInt() else K_INK

private fun MainActivity.discoverHeader(platform: String): View {
    val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(6)) }
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val titleBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    val line = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    line.addView(ksText("KOMI ", 25f, ink())); line.addView(ksText("STORE", 25f, K_RED))
    titleBox.addView(line); titleBox.addView(ksText("發現 · DISCOVER APPS", 11f, K_MUTED, true))
    top.addView(titleBox, LinearLayout.LayoutParams(0, -2, 1f))
    val search = ksBtn("⌕", false, true); search.setOnClickListener { push(Scr.Search) }; top.addView(search); top.addView(Space(this), LinearLayout.LayoutParams(dp(6), 1))
    val plat = ksBtn("🤖  $platform  ⌄", true, true); plat.setOnClickListener { showPlatformSheet() }; top.addView(plat)
    wrap.addView(top)
    val divider = View(this); divider.setBackgroundColor(K_INK); wrap.addView(divider, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(8) })
    return wrap
}
private fun MainActivity.simpleHeader(title: String, platform: String): View {
    val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(6)) }
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    top.addView(ksText(title, 25f, ink()), LinearLayout.LayoutParams(0, -2, 1f))
    val search = ksBtn("⌕", false, true); search.setOnClickListener { push(Scr.Search) }; top.addView(search); top.addView(Space(this), LinearLayout.LayoutParams(dp(6), 1))
    val plat = ksBtn("🤖  $platform  ⌄", true, true); plat.setOnClickListener { showPlatformSheet() }; top.addView(plat)
    wrap.addView(top); val d = View(this); d.setBackgroundColor(K_INK); wrap.addView(d, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(8) }); return wrap
}
private fun MainActivity.simpleTitle(title: String): View {
    val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(6)) }
    wrap.addView(ksText(title, 25f, ink())); val d = View(this); d.setBackgroundColor(K_INK); wrap.addView(d, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(8) }); return wrap
}
private fun MainActivity.libraryHeader(): View {
    val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(6)) }
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    top.addView(ksText(kt("应用库", "應用庫", "Library"), 25f, ink()), LinearLayout.LayoutParams(0, -2, 1f))
    val tools = ksBtn("☰  ┄  ⋮", false, true); tools.setOnClickListener { toast(kt("筛选 / 刷新 / 更多", "篩選 / 重新整理 / 更多", "Filter / Refresh / More")) }; top.addView(tools)
    wrap.addView(top); val d = View(this); d.setBackgroundColor(K_INK); wrap.addView(d, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(8) }); return wrap
}
private fun MainActivity.categoryChips(): View {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(14), dp(4), dp(14), dp(6)) }
    val cats = listOf("全部" to "All", "人工智能" to "AI", "隐私" to "Privacy", "网络" to "Network", "媒体" to "Media", "社交" to "Social", "阅读" to "Reading", "工具" to "Tools")
    val cur = ksStr("cat", "全部")
    val sc = HorizontalScrollView(this); sc.isHorizontalScrollBarEnabled = false
    for ((c, en) in cats) {
        val active = c == cur
        val tv = ksText(if (c == "全部" && ksStr("lang", "zh") == "en") en else if (c == "全部" && ksStr("lang", "zh") == "tw") "全部" else c, 13f, if (active) Color.WHITE else ink(), true).apply {
            setPadding(dp(14), dp(8), dp(14), dp(8)); background = GradientDrawable().apply { setColor(if (active) K_RED else K_PAPER); setStroke(dp(2), K_INK) }
            setOnClickListener { ksSetStr("cat", c); render() }
        }
        val w = KomiShadow(this, tv, 3); w.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(10) }; row.addView(w)
    }
    sc.addView(row); return sc
}
private fun MainActivity.rankChips(): View {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(14), dp(4), dp(14), dp(10)) }
    val cur = ksStr("rank", "趋势")
    for ((c, en) in listOf("趋势" to "Trending", "新发布" to "New", "热门" to "Hot")) {
        val active = c == cur
        val label = when (ksStr("lang", "zh")) { "en" -> en; "tw" -> if (c == "趋势") "趨勢" else if (c == "新发布") "新發布" else "熱門"; else -> c }
        val tv = ksText(label, 13f, if (active) Color.WHITE else ink(), true).apply {
            setPadding(dp(14), dp(8), dp(14), dp(8)); background = GradientDrawable().apply { setColor(if (active) K_RED else K_PAPER); setStroke(dp(2), K_INK) }
            setOnClickListener { ksSetStr("rank", c); render() }
        }
        row.addView(KomiShadow(this, tv, 3), LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(10) })
    }
    return row
}
private fun MainActivity.showPlatformSheet() {
    val dlg = Dialog(this); val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(12), dp(18), dp(24)); background = GradientDrawable().apply { setColor(K_PAPER); cornerRadius = dp(18) * 1f } }
    val handle = View(this).apply { background = GradientDrawable().apply { setColor(K_INK); cornerRadius = dp(2) * 1f } }
    box.addView(handle, LinearLayout.LayoutParams(dp(42), dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(18) })
    val title = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val bar = View(this).apply { setBackgroundColor(K_RED) }; title.addView(bar, LinearLayout.LayoutParams(dp(4), dp(22)).apply { marginEnd = dp(8) })
    title.addView(ksText(kt("选择你的系统", "選擇你的系統", "Choose your platform"), 19f, K_INK), LinearLayout.LayoutParams(0, -2, 1f))
    title.addView(ksText("对应", 12f, K_MUTED, false)); box.addView(title); box.addView(Space(this), LinearLayout.LayoutParams(1, dp(14)))
    val cur = ksStr("platform", "Android")
    for ((name, icon) in listOf("所有平台" to "▣", "Android" to "🤖", "macOS" to "⌘", "Windows" to "▤", "Linux" to "🐧")) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(12)) }
        row.addView(ksText(icon, 18f, K_INK, false), LinearLayout.LayoutParams(dp(36), -2))
        row.addView(ksText(name, 16f, K_INK, false), LinearLayout.LayoutParams(0, -2, 1f))
        if (name == cur) row.addView(ksText("✓", 19f, K_RED, true))
        row.setOnClickListener { ksSetStr("platform", name); dlg.dismiss(); render() }
        box.addView(row)
    }
    dlg.setContentView(box); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT)); dlg.window?.setGravity(Gravity.BOTTOM); dlg.window?.setLayout(-1, -2); dlg.show()
}
private fun MainActivity.komiBottomNav(tab: Int): View {
    val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(K_PAPER) }
    val d = View(this); d.setBackgroundColor(K_INK); wrap.addView(d, LinearLayout.LayoutParams(-1, dp(2)))
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(6), dp(5), dp(6), dp(5)) }
    val items = listOf("◎" to kt("发现", "發現", "Discover"), "▥" to kt("排行榜", "排行榜", "Rankings"), "▦" to kt("应用库", "應用庫", "Library"), "●" to kt("个人资料", "個人資料", "Profile"))
    for ((i, it) in items.withIndex()) {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(0, dp(4), 0, dp(3)); setOnClickListener { ksPrefs().edit().putInt("tab", i).apply(); render() } }
        val icon = ksText(it.first, 17f, if (i == tab) Color.WHITE else K_INK, true).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(4), dp(12), dp(5)); background = if (i == tab) GradientDrawable().apply { setColor(K_RED); setStroke(dp(2), K_INK) } else null }
        col.addView(icon); col.addView(ksText(it.second, 11f, K_INK, i == tab).also { it.setPadding(0, dp(4), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
    }
    wrap.addView(row); return wrap
}
private fun MainActivity.ksStoreQuery(): String {
    val cat = ksStr("cat", "全部"); val plat = ksStr("platform", "Android"); val rank = ksStr("rank", "趋势"); val tab = ksPrefs().getInt("tab", 0)
    val parts = mutableListOf("archived:false", "fork:false")
    when (plat) { "Android" -> parts.add("topic:android"); "Windows" -> parts.add("topic:windows"); "macOS" -> parts.add("topic:macos"); "Linux" -> parts.add("topic:linux"); else -> parts.add("stars:>800") }
    when (cat) { "人工智能" -> parts.add("topic:ai"); "隐私" -> parts.add("topic:privacy"); "网络" -> parts.add("topic:network"); "媒体" -> parts.add("topic:media"); "社交" -> parts.add("topic:social"); "阅读" -> parts.add("topic:reading"); "工具" -> parts.add("topic:tools"); else -> {} }
    if (tab == 1) when (rank) { "新发布" -> parts.add("created:>2025-01-01"); "热门" -> parts.add("stars:>10000"); else -> parts.add("created:>2023-01-01") }
    return parts.joinToString(" ")
}
private fun MainActivity.loadStoreCards(body: LinearLayout, g: Int, cols: Int) {
    val q = ksStoreQuery()
    body.addView(ksText(kt("正在发现应用…", "正在發現應用…", "Discovering apps…"), 13f, K_MUTED, false).also { it.setPadding(0, dp(16), 0, dp(16)) })
    bg({ Api.obj(this, "/search/repositories?q=${Net.urlEnc(q)}&sort=stars&order=desc&per_page=10") }) { obj, err ->
        body.removeAllViews()
        if (err != null || obj == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = obj.ar("items")?.objs() ?: emptyList()
        if (items.isEmpty()) { body.addView(ksText(kt("没有找到应用，换个分类或平台试试", "沒有找到應用，換個分類或平台試試", "No apps found. Try another category or platform."), 14f, K_MUTED, false).also { it.setPadding(0, dp(24), 0, dp(24)) }); return@bg }
        fillCards(body, items.take(10), cols, false)
    }
}
private fun MainActivity.loadRankCards(body: LinearLayout, g: Int, cols: Int) {
    loadStoreCards(body, g, cols)
}
private fun MainActivity.fillCards(parent: LinearLayout, items: List<JSONObject>, cols: Int, ranking: Boolean) {
    if (cols == 2) {
        var i = 0
        while (i < items.size) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            for (j in 0 until 2) {
                val idx = i + j
                if (idx < items.size) {
                    val card = storeCard(items[idx], ranking)
                    val wrap = KomiShadow(this, card, 4); wrap.layoutParams = LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8); bottomMargin = dp(12) }
                    row.addView(wrap)
                } else row.addView(Space(this), LinearLayout.LayoutParams(0, 1, 1f))
            }
            parent.addView(row, LinearLayout.LayoutParams(-1, -2)); i += 2
        }
    } else for (r in items) { val card = storeCard(r, ranking); val wrap = KomiShadow(this, card, 5); wrap.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) }; parent.addView(wrap) }
}
private fun MainActivity.storeCard(r: JSONObject, ranking: Boolean): View {
    val full = r.s("full_name"); val name = r.s("name").ifBlank { full.substringAfter('/') }
    val favList = ksList("favs"); val isFav = favList.contains(full)
    val card = ksCard(this, 12)
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.TOP }
    val icon = ksText(name.take(1).uppercase(), 22f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(K_INK); setStroke(dp(2), K_INK) } }
    top.addView(icon, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(10) })
    val tc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    tc.addView(ksText(name, 17f, ink()))
    val owner = full.substringBefore('/'); val lang = r.s("language").ifBlank { "—" }
    tc.addView(ksText("@$owner ◆ $lang", 12f, K_MUTED, false).also { it.setPadding(0, dp(4), 0, 0) })
    top.addView(tc, LinearLayout.LayoutParams(0, -2, 1f))
    val fav = ksText(if (isFav) "★" else "☆", 18f, K_RED, true); fav.setPadding(dp(6), 0, 0, 0)
    fav.setOnClickListener { ksToggleFav(full); toast(if (ksList("favs").contains(full)) kt("已收藏", "已收藏", "Saved") else kt("已取消收藏", "已取消收藏", "Removed")); render() }
    top.addView(fav)
    card.addView(top)
    val desc = r.s("description").ifBlank { kt("开源跨平台应用", "開源跨平台應用", "Open-source cross-platform app") }
    card.addView(ksText(desc, 13f, ink(), false).also { it.setPadding(0, dp(10), 0, 0); it.maxLines = 3; it.setLineSpacing(dp(2).toFloat(), 1.1f) })
    val plats = storePlatforms(r)
    val prow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    for (p in plats.take(3)) { val b = ksText(p, 11f, ink(), true).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = GradientDrawable().apply { setColor(K_CREAM); setStroke(dp(2), K_INK) } }; prow.addView(b, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(6); topMargin = dp(10) }) }
    card.addView(prow)
    val div = View(this); div.setBackgroundColor(K_INK); card.addView(div, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(10) })
    val meta = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(8), 0, 0) }
    meta.addView(ksText("★ ${U.knum(r.lg("stargazers_count"))}   ⤓ ${U.knum(r.lg("watchers_count"))}   ◷ ${U.fmtAgo(r.s("pushed_at"))}", 11.5f, K_MUTED, false), LinearLayout.LayoutParams(0, -2, 1f))
    val read = ksText("Read ›", 12f, K_INK, true); meta.addView(read); card.addView(meta)
    card.setOnClickListener { ksAddRecent(full); push(Scr.StoreApp(full)) }
    if (ranking) {
        val badge = ksText("+${(r.lg("stargazers_count") / 100).coerceAtLeast(1)}", 11f, Color.WHITE, true).apply { setPadding(dp(7), dp(4), dp(7), dp(4)); rotation = 7f; background = GradientDrawable().apply { setColor(K_RED); setStroke(dp(2), K_INK) } }
        top.addView(badge, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(4) })
    }
    return card
}
private fun MainActivity.storePlatforms(r: JSONObject): List<String> {
    val t = (r.ar("topics")?.let { a -> (0 until a.length()).joinToString(" ") { a.optString(it) } } ?: "").lowercase()
    val l = r.s("language").lowercase(); val out = mutableListOf<String>()
    if (t.contains("android") || l == "kotlin" || l == "dart") out.add("🤖 Android")
    if (t.contains("windows") || t.contains("win32") || l == "c#" || l == "c++") out.add("▤ Windows")
    if (t.contains("macos") || t.contains("mac") || l == "swift") out.add("⌘ macOS")
    if (t.contains("linux") || t.contains("gtk") || t.contains("rust") || l == "rust" || l == "c" || l == "python") out.add("🐧 Linux")
    if (out.isEmpty()) out.add("▣ 所有平台")
    return out
}
private fun MainActivity.renderLibrary(body: LinearLayout) {
    val search = EditText(this).apply { hint = kt("搜索应用", "搜尋應用", "Search apps"); textSize = 14f; setTextColor(K_INK); setHintTextColor(K_MUTED); setSingleLine(true); background = GradientDrawable().apply { setColor(K_PAPER); setStroke(dp(2), K_INK); cornerRadius = 0f }; setPadding(dp(10), dp(10), dp(10), dp(10)) }
    body.addView(KomiShadow(this, search, 4), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    body.addView(ksText("${kt("已是最新", "已是最新", "Up to date")} · 1", 16f, ink()).also { it.setPadding(0, dp(2), 0, dp(10)) })
    val apps = mutableListOf<Triple<String, String, String>>()
    apps.add(Triple("Komi Store", "komi-store", "v1.9.4 (2026-12-23)"))
    for (f in ksList("library")) apps.add(Triple(f.substringAfter('/'), f, kt("已追踪", "已追蹤", "Tracked")))
    for ((nm, repo, ver) in apps) {
        val c = ksCard(this, 10)
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val ico = ksText("🐱", 22f, K_INK, false).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(K_INK); setStroke(dp(2), K_INK) } }
        row.addView(ico, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(10) })
        val cc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        cc.addView(ksText(nm, 17f, K_INK)); cc.addView(ksText(repo, 12f, K_MUTED, false).also { it.setPadding(0, dp(3), 0, 0) }); cc.addView(ksText(ver, 12f, K_MUTED, false).also { it.setPadding(0, dp(3), 0, 0) })
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        val ext = ksText("↗", 18f, K_INK, true).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); setOnClickListener { openBrowser(this@renderLibrary, if (repo.contains('/')) "https://github.com/$repo" else "https://github.com/mcajun87/linux-native-apps") } }
        row.addView(ext); val dots = ksText("⋮", 20f, K_INK, true).apply { setPadding(dp(8), dp(4), dp(4), dp(6)); setOnClickListener { toast(if (repo == "komi-store") "Komi Store 1.9.4" else repo) } }; row.addView(dots)
        c.addView(row); body.addView(KomiShadow(this, c, 4), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    }
    val fab = ksText("+", 26f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(K_RED); setStroke(dp(2), K_INK) }; layoutParams = LinearLayout.LayoutParams(dp(54), dp(54)); setOnClickListener { ksPrefs().edit().putInt("tab", 0).apply(); render() } }
    body.addView(KomiShadow(this, fab, 4), LinearLayout.LayoutParams(dp(58), dp(58)).apply { gravity = Gravity.END; topMargin = dp(10) })
}
private fun MainActivity.renderProfile(body: LinearLayout) {
    val acc = store.current()
    if (store.token().isBlank() || acc == null) {
        val c = ksCard(this, 18); c.gravity = Gravity.CENTER_HORIZONTAL
        c.addView(ksText("●", 46f, Color.parseColor("#9C8F7B"), false).also { it.gravity = Gravity.CENTER })
        c.addView(ksText("${kt("登录", "登入", "Sign in")} GITHUB", 19f, K_INK).also { it.setPadding(0, dp(12), 0, 0) })
        c.addView(ksText(kt("解锁完整体验。管理您的应用、同步偏好设置，更快地浏览。", "解鎖完整體驗。管理您的應用、同步偏好設定，更快地瀏覽。", "Unlock the full experience. Manage apps and sync preferences."), 13f, K_MUTED, false).also { it.gravity = Gravity.CENTER; it.setPadding(0, dp(8), 0, dp(14)); it.setLineSpacing(dp(2).toFloat(), 1.15f) })
        val login = ksBtn(kt("登录", "登入", "Sign in"), true); login.layoutParams = LinearLayout.LayoutParams(-1, dp(46)); login.setOnClickListener { showLoginDialog { render() } }
        c.addView(login); body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(16) })
    } else {
        val c = ksCard(this, 14); val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        row.addView(avatarView(acc.login, acc.login.take(1), 42, true)); row.addView(Ui.hspace(this, 10))
        val cc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; cc.addView(ksText("@${acc.login}", 16f, K_INK)); cc.addView(ksText(kt("已登录 GitHub", "已登入 GitHub", "Signed in to GitHub"), 12f, K_MUTED, false))
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); c.addView(row); body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    }
    val quick = ksCard(this, 0)
    profileRow(quick, "♥", kt("收藏", "收藏", "Favorites"), kt("本地保存的收藏仓库", "本地儲存的收藏倉庫", "Saved repositories"), "favorites")
    val line = View(this); line.setBackgroundColor(K_INK); quick.addView(line, LinearLayout.LayoutParams(-1, dp(2)))
    profileRow(quick, "◷", kt("最近查看", "最近查看", "Recently viewed"), kt("你访问过的仓库", "你造訪過的倉庫", "Repositories you opened"), "recent")
    body.addView(KomiShadow(this, quick), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    body.addView(ksText(kt("更新", "更新", "Updates"), 16f, K_INK).also { it.setPadding(0, dp(4), 0, dp(6)) })
    val up = ksCard(this, 0)
    profileRow(up, "♬", kt("更新内容", "更新內容", "What's new"), kt("最近版本的亮点。", "最近版本的亮點。", "Highlights of recent releases."), "changelog")
    val l2 = View(this); l2.setBackgroundColor(K_INK); up.addView(l2, LinearLayout.LayoutParams(-1, dp(2)))
    profileRow(up, "♧", kt("公告", "公告", "Announcements"), kt("资讯、调查和重要通知。", "資訊、調查和重要通知。", "News, surveys and important notices."), "announcements")
    body.addView(KomiShadow(this, up), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    body.addView(ksText(kt("应用", "應用", "App"), 16f, K_INK).also { it.setPadding(0, dp(4), 0, dp(6)) })
    val app = ksCard(this, 0)
    profileRow(app, "☰", kt("调整", "調整", "Settings"), kt("应用设置、主题、网络、翻译、高级…", "應用設定、主題、網路、翻譯、進階…", "App settings, theme, network, translation, advanced…"), "settings")
    val l3 = View(this); l3.setBackgroundColor(K_INK); app.addView(l3, LinearLayout.LayoutParams(-1, dp(2)))
    profileRow(app, "ⓘ", kt("关于", "關於", "About"), kt("版本、社区、法律", "版本、社群、法律", "Version, community, legal"), "aboutapp")
    body.addView(KomiShadow(this, app), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
}
private fun MainActivity.profileRow(parent: LinearLayout, icon: String, title: String, sub: String, kind: String) {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(12), dp(12), dp(12)); setOnClickListener { push(Scr.KomiPage(kind)) } }
    val ic = ksText(icon, 18f, K_INK, false).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(K_CREAM); setStroke(dp(2), K_INK) } }
    row.addView(ic, LinearLayout.LayoutParams(dp(38), dp(38)).apply { marginEnd = dp(12) })
    val cc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; cc.addView(ksText(title, 15f, K_INK)); cc.addView(ksText(sub, 12f, K_MUTED, false).also { it.setPadding(0, dp(3), 0, 0) })
    row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ksText("›", 20f, K_INK, false)); parent.addView(row, LinearLayout.LayoutParams(-1, -2))
}

fun MainActivity.komiPageView(s: Scr.KomiPage, g: Int): View {
    val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackground(KomiGridDrawable(if (ksStr("paper", "day") == "night") 0xFF1C1A17.toInt() else K_CREAM, if (ksStr("paper", "day") == "night") 0xFF2B2822.toInt() else K_LINE)) }
    val titles = mapOf("favorites" to kt("收藏", "收藏", "Favorites"), "recent" to kt("最近查看", "最近查看", "Recently viewed"), "changelog" to kt("更新内容", "更新內容", "What's new"), "announcements" to kt("公告", "公告", "Announcements"), "settings" to kt("调整", "調整", "Settings"), "aboutapp" to kt("应用信息", "應用資訊", "App info"))
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(10), dp(12), dp(10)); setBackgroundColor(K_PAPER) }
    val back = ksBtn("←", false, true); back.setOnClickListener { pop() }; head.addView(back); head.addView(Space(this), LinearLayout.LayoutParams(dp(10), 1))
    head.addView(ksText(titles[s.kind] ?: "", 22f, K_INK)); root.addView(head)
    val d = View(this); d.setBackgroundColor(K_INK); root.addView(d, LinearLayout.LayoutParams(-1, dp(2)))
    val sc = ScrollView(this); val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(14), dp(14), dp(28)) }; sc.addView(body); root.addView(sc, LinearLayout.LayoutParams(-1, 0, 1f))
    when (s.kind) {
        "favorites" -> renderRepoList(body, ksList("favs"), true)
        "recent" -> renderRepoList(body, ksList("recent"), false)
        "changelog" -> renderChangelog(body)
        "announcements" -> renderAnnouncement(body)
        "settings" -> renderSettings(body)
        "aboutapp" -> renderAppInfo(body)
    }
    return root
}
private fun MainActivity.renderRepoList(body: LinearLayout, list: List<String>, fav: Boolean) {
    if (list.isEmpty()) { body.addView(ksText(if (fav) kt("还没有收藏仓库", "還沒有收藏倉庫", "No saved repositories yet") else kt("还没有最近查看", "還沒有最近查看", "No recently viewed repositories"), 15f, K_MUTED, false).also { it.setPadding(0, dp(40), 0, dp(40)) }); return }
    for (f in list.reversed()) {
        val c = ksCard(this, 12); c.addView(ksText(f.substringAfter('/'), 16f, K_INK)); c.addView(ksText(f.substringBefore('/'), 12f, K_MUTED, false).also { it.setPadding(0, dp(4), 0, 0) })
        c.setOnClickListener { push(Scr.StoreApp(f)) }; body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    }
    body.addView(ksBtn(kt("返回", "返回", "Back"), false).also { it.setOnClickListener { pop() } })
}
private fun MainActivity.renderChangelog(body: LinearLayout) {
    val data = listOf(Triple("1.9.4", "2026-10-23", listOf("新增|可在“调整 → 开发者与诊断”中分享诊断日志和最新的崩溃报告。", "修复|在 Classic 中，已安装应用的页面不再卡死。", "修复|README 中的表格（如团队和贡献者列表）不再显示为代码。", "修复|版本列表为空时，会先到 GitHub 确认，再显示“尚未发布任何版本”。", "修复|检查更新后会立即显示“更新”按钮，并打开新版本。", "修复|应用在 Komi Store 之外更新后，更新前的签名校验仍保持开启。")), Triple("1.9.3", "2026-10-22", listOf("修复|优化应用列表滚动性能与镜像下载稳定性。", "修复|调整深色模式下的文字对比度。")))
    for ((ver, date, items) in data) {
        val c = ksCard(this, 14); c.addView(ksText(ver, 18f, K_INK)); c.addView(ksText(date, 12f, K_MUTED, false).also { it.setPadding(0, dp(4), 0, dp(10)) })
        for (raw in items) {
            val kind = raw.substringBefore("|"); val txt = raw.substringAfter("|")
            c.addView(ksText(kind, 13f, K_RED).also { it.setPadding(0, dp(6), 0, dp(4)) })
            val box = TextView(this).apply { text = "•  $txt"; textSize = 13.5f; setTextColor(K_INK); typeface = AppFonts.get(this@renderChangelog, false); setPadding(dp(10), dp(8), dp(10), dp(8)); background = GradientDrawable().apply { setColor(K_PAPER); setStroke(dp(2), K_INK) }; setLineSpacing(dp(2).toFloat(), 1.15f) }
            c.addView(box, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(6) })
        }
        body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    }
}
private fun MainActivity.renderAnnouncement(body: LinearLayout) {
    val c = ksCard(this, 14)
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    top.addView(ksText("⚠", 16f, K_RED), LinearLayout.LayoutParams(dp(26), -2)); top.addView(ksText(kt("状态", "狀態", "Status"), 12f, K_MUTED, false), LinearLayout.LayoutParams(0, -2, 1f)); top.addView(ksText("●  ${kt("已确认", "已確認", "Confirmed")}", 12f, K_RED))
    c.addView(top)
    c.addView(ksText("Komi Store is growing, and I'm building a maintainer team", 18f, K_INK).also { it.setPadding(0, dp(12), 0, dp(10)); it.setLineSpacing(dp(2).toFloat(), 1.12f) })
    c.addView(ksText("Komi Store is growing, so I'm putting together a small team to help maintain it. It's passed 16k stars and has around 72 open issues, and right now one person handles the whole thing ^^. I'm looking for people who care about open-source apps, design, and community support.", 14f, K_INK, false).also { it.setLineSpacing(dp(2).toFloat(), 1.18f) })
    c.addView(ksText(kt("阅读更多", "閱讀更多", "Read more"), 13f, K_INK).also { it.setPadding(dp(8), dp(12), 0, 0); it.setOnClickListener { openBrowser(this, "https://github.com/komi-store") } })
    val close = ksText(kt("关闭", "關閉", "Close"), 13.5f, K_INK).apply { gravity = Gravity.END; setPadding(dp(8), dp(10), dp(8), dp(4)); setOnClickListener { pop() } }
    c.addView(close); body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2))
}
private fun MainActivity.sectionHeader(text: String): View {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(16), 0, dp(6)) }
    val bar = View(this); bar.setBackgroundColor(K_RED); row.addView(bar, LinearLayout.LayoutParams(dp(5), dp(22)).apply { marginEnd = dp(8) })
    row.addView(ksText(text, 18f, ink()), LinearLayout.LayoutParams(0, -2, 1f))
    return row
}
private fun MainActivity.settingRow(parent: LinearLayout, title: String, sub: String, right: String, onClick: (() -> Unit)? = null) {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(10), dp(12), dp(10)) }
    val cc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; cc.addView(ksText(title, 14.5f, ink())); cc.addView(ksText(sub, 12f, K_MUTED, false).also { it.setPadding(0, dp(3), 0, 0) })
    row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
    if (right.isNotBlank()) row.addView(ksText(right, 12.5f, K_INK, true).also { it.setPadding(dp(8), dp(4), dp(4), dp(4)) })
    if (onClick != null) row.setOnClickListener { onClick() }
    parent.addView(row, LinearLayout.LayoutParams(-1, -2))
}
private fun MainActivity.settingDivider(parent: LinearLayout) { val v = View(this); v.setBackgroundColor(K_INK); parent.addView(v, LinearLayout.LayoutParams(-1, dp(2))) }
private fun MainActivity.settingGroup(parent: LinearLayout, build: (LinearLayout) -> Unit) { val c = ksCard(this, 0); build(c); parent.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) }) }
private fun MainActivity.renderSettings(body: LinearLayout) {
    body.addView(sectionHeader(kt("外观与显示", "外觀與顯示", "Appearance & display")))
    val lang = ksStr("lang", "zh"); val paper = ksStr("paper", "day"); val layout = ksStr("layout", "list")
    settingGroup(body) { c ->
        val p = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(12), dp(10), dp(12), dp(6)) }
        val p1 = ksBtn("MANGA\nInked comic panels", false, true); p1.setPadding(dp(14), dp(12), dp(14), dp(12)); p1.background = GradientDrawable().apply { setColor(K_CREAM); setStroke(dp(3), K_RED) }
        val p2 = ksBtn("CLASSIC\nClean Material 3", false, true); p2.setPadding(dp(14), dp(12), dp(14), dp(12)); p2.background = GradientDrawable().apply { setColor(Color.parseColor("#ECEAF2")); setStroke(dp(2), K_INK) }
        p.addView(p1, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) }); p.addView(p2, LinearLayout.LayoutParams(0, -2, 1f)); p1.setOnClickListener { toast("MANGA") }; p2.setOnClickListener { toast("CLASSIC") }; c.addView(p)
        val accentRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(12), dp(6), dp(12), dp(12)) }
        for ((i, col) in listOf(K_RED, 0xFF2D5BD3.toInt(), 0xFFE39B1B.toInt(), 0xFF56A9B4.toInt(), K_INK).withIndex()) {
            val sw = View(this).apply { background = GradientDrawable().apply { setColor(col); setStroke(dp(if (i == 0) 3 else 2), K_INK) }; setOnClickListener { toast("Accent $i") } }
            accentRow.addView(sw, LinearLayout.LayoutParams(dp(34), dp(34)).apply { marginEnd = dp(10) })
        }
        c.addView(accentRow); settingDivider(c)
        settingRow(c, kt("纸张", "紙張", "Paper"), "", "") { ksSetStr("paper", if (ksStr("paper", "day") == "day") "night" else "day"); render() }
        c.addView(ksText("白天  /  夜晚  /  NORD", 13f, K_RED).also { it.setPadding(dp(12), 0, 0, dp(10)) }); settingDivider(c)
        settingRow(c, kt("仓库布局", "倉庫布局", "Repository layout"), kt("列表 / 网格", "列表 / 網格", "List / Grid"), if (layout == "grid") "网格" else "列表") { ksSetStr("layout", if (layout == "grid") "list" else "grid"); render() }; settingDivider(c)
        settingRow(c, kt("刷新率", "重新整理率", "Refresh rate"), kt("自动由系统决定", "自動由系統決定", "Automatic by system"), kt("自动", "自動", "Auto")) { toast("自动 / 60 / 90 / 120 Hz") }; settingDivider(c)
        settingRow(c, kt("选择语言", "選擇語言", "Language"), when (lang) { "en" -> "English"; "tw" -> "繁體中文"; else -> "简体中文" }, "⌄") {
            AlertDialog.Builder(this).setTitle(kt("选择语言", "選擇語言", "Language")).setItems(arrayOf("简体中文", "繁體中文", "English")) { _, w -> ksSetStr("lang", listOf("zh", "tw", "en")[w]); render() }.show()
        }
    }
    body.addView(sectionHeader(kt("连接", "連線", "Connections")))
    settingGroup(body) { c ->
        for ((t, s) in listOf(kt("主连接", "主連線", "Primary connection") to "系统", kt("搜索与元数据", "搜尋與中繼資料", "Search & metadata") to kt("分范围覆盖", "分範圍覆蓋", "Scoped override"), kt("下载", "下載", "Downloads") to kt("分范围覆盖", "分範圍覆蓋", "Scoped override"), kt("翻译", "翻譯", "Translation") to kt("分范围覆盖", "分範圍覆蓋", "Scoped override"))) { settingRow(c, t, s, "›") { toast(s) }; settingDivider(c) }
        settingRow(c, "GitHub 镜像", "默认 (github.com)", "›") { toast("默认 GitHub / 自定义镜像") }; settingDivider(c)
        settingRow(c, kt("自定义代码托管平台", "自訂程式碼託管平台", "Custom Git host"), kt("添加 Forgejo 或 Gitea 主机", "新增 Forgejo 或 Gitea 主機", "Add Forgejo or Gitea host"), "›") { toast("Codeberg / Forgejo / Gitea") }; settingDivider(c)
        settingRow(c, kt("翻译服务", "翻譯服務", "Translation service"), "Google", "›") { toast("Google / DeepL / 自定义") }; settingDivider(c)
        settingRow(c, kt("自动翻译仓库", "自動翻譯倉庫", "Auto-translate repos"), kt("打开仓库时自动翻译 README 和发布说明", "開啟倉庫時自動翻譯 README 和發布說明", "Translate README and releases on open"), if (ksBool("auto_tr", false)) "ON" else "OFF") { ksSet("auto_tr", !ksBool("auto_tr", false)); render() }
    }
    body.addView(sectionHeader(kt("安装与更新", "安裝與更新", "Install & update")))
    settingGroup(body) { c ->
        val install = ksStr("install", "默认")
        for ((name, sub) in listOf("默认" to kt("标准系统安装对话框", "標準系統安裝對話框", "Standard system install dialog"), "Shizuku" to kt("无需确认的静默安装", "無需確認的靜默安裝", "Silent install via Shizuku"), "Root" to kt("通过 Magisk / KernelSU / APatch", "透過 Magisk / KernelSU / APatch", "Via Magisk / KernelSU / APatch"), "第三方安装器" to kt("交给选择的安装应用", "交給選擇的安裝應用", "Hand off to chosen installer"))) {
            settingRow(c, name, sub, if (install == name) "●" else "○") { ksSetStr("install", name); render() }; settingDivider(c)
        }
        settingRow(c, kt("后台检查更新", "背景檢查更新", "Background update checks"), kt("每 12 小时", "每 12 小時", "Every 12 hours"), if (ksBool("bg_check", true)) "ON" else "OFF") { ksSet("bg_check", !ksBool("bg_check", true)); render() }; settingDivider(c)
        settingRow(c, kt("默认测试版渠道", "預設測試版渠道", "Default beta channel"), kt("新追踪的应用默认包含测试版", "新追蹤的應用預設包含測試版", "Include prereleases for new apps"), if (ksBool("beta", false)) "ON" else "OFF") { ksSet("beta", !ksBool("beta", false)); render() }; settingDivider(c)
        settingRow(c, kt("已跳过的更新", "已跳過的更新", "Skipped updates"), kt("你已选择忽略的版本", "你已選擇忽略的版本", "Versions you chose to skip"), "›") { toast("暂无已跳过的更新") }
    }
    body.addView(sectionHeader(kt("隐私与数据", "隱私與資料", "Privacy & data")))
    settingGroup(body) { c ->
        settingRow(c, kt("已下载的 APK", "已下載的 APK", "Downloaded APKs"), kt("占用：0 B", "佔用：0 B", "Size: 0 B"), kt("清除", "清除", "Clear")) { toast("已清除下载缓存") }; settingDivider(c)
        settingRow(c, kt("隐藏我已查看过的仓库", "隱藏我已查看過的倉庫", "Hide viewed repos"), kt("在信息流和搜索中跳过已查看的仓库", "在資訊流和搜尋中跳過已查看的倉庫", "Skip viewed repositories"), if (ksBool("hide_seen", false)) "ON" else "OFF") { ksSet("hide_seen", !ksBool("hide_seen", false)); render() }; settingDivider(c)
        settingRow(c, kt("清除浏览记录", "清除瀏覽記錄", "Clear history"), kt("忘记你打开过哪些仓库", "忘記你開啟過哪些倉庫", "Forget which repos you opened"), kt("清除", "清除", "Clear")) { ksSaveList("recent", emptyList()); toast("已清除浏览记录") }; settingDivider(c)
        settingRow(c, kt("已隐藏的仓库", "已隱藏的倉庫", "Hidden repositories"), kt("从信息流和搜索中排除", "從資訊流和搜尋中排除", "Excluded from feed and search"), "›") { toast("暂无已隐藏的仓库") }; settingDivider(c)
        settingRow(c, kt("检测剪贴板中的仓库链接", "偵測剪貼簿中的倉庫連結", "Detect repo links in clipboard"), "github.com / codeberg.org", if (ksBool("clip", false)) "ON" else "OFF") { ksSet("clip", !ksBool("clip", false)); render() }; settingDivider(c)
        settingRow(c, kt("访问令牌", "存取權杖", "Access token"), kt("点按管理", "點按管理", "Tap to manage"), "›") { showLoginDialog { render() } }
    }
    body.addView(sectionHeader(kt("应用", "應用", "App")))
    settingGroup(body) { c -> settingRow(c, kt("发送反馈", "傳送意見反應", "Send feedback"), kt("每一条反馈我们都会阅读", "每一條意見我們都會閱讀", "We read every message"), "›") { openBrowser(this, "https://github.com/mcajun87/linux-native-apps/issues") } }
    body.addView(sectionHeader(kt("开发者与诊断", "開發者與診斷", "Developer & diagnostics")))
    settingGroup(body) { c -> settingRow(c, kt("分享诊断日志", "分享診斷日誌", "Share diagnostics"), kt("会话日志、最近的崩溃报告和设备信息", "工作階段日誌、最近的崩潰報告和裝置資訊", "Session logs, recent crashes and device info"), kt("分享", "分享", "Share")) { shareText("MiniHIPS/CodeBox diagnostics\nAndroid ${android.os.Build.VERSION.RELEASE} / ${android.os.Build.MODEL}") } }
}
private fun MainActivity.renderAppInfo(body: LinearLayout) {
    val top = ksCard(this, 14)
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val logo = ksText("🐱", 28f, Color.WHITE, false).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(K_INK); setStroke(dp(2), K_INK) } }
    row.addView(logo, LinearLayout.LayoutParams(dp(62), dp(62)).apply { marginEnd = dp(12) })
    val cc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    cc.addView(ksText("KOMI STORE", 18f, K_INK)); cc.addView(ksText("1.9.4", 12f, K_MUTED, false).also { it.setPadding(0, dp(4), 0, 0) })
    cc.addView(ksText(kt("面向 GitHub、Codeberg 和 Forgejo 发布版的跨平台应用商店。", "面向 GitHub、Codeberg 和 Forgejo 發布版的跨平台應用商店。", "Cross-platform app store for GitHub, Codeberg and Forgejo releases."), 12.5f, K_MUTED, false).also { it.setPadding(0, dp(4), 0, 0); it.setLineSpacing(dp(2).toFloat(), 1.1f) })
    row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); top.addView(row); body.addView(KomiShadow(this, top), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    body.addView(ksText(kt("连接", "連線", "Connect"), 17f, K_INK).also { it.setPadding(0, dp(8), 0, dp(8)) })
    val comm = ksCard(this, 12); comm.addView(ksText(kt("加入社区", "加入社群", "Join the community"), 17f, K_INK))
    val grid = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(10), 0, dp(4)) }
    val links = listOf("Telegram" to "https://t.me/", "Discord" to "https://discord.com/", "Mastodon" to "https://mastodon.social/", "Reddit" to "https://reddit.com/", "GitHub" to "https://github.com/", "网站" to "https://github.com/")
    for (r in 0..1) { val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }; for (c in 0..2) { val (n, url) = links[r * 3 + c]; val cell = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(dp(6), dp(12), dp(6), dp(12)); background = GradientDrawable().apply { setColor(Color.parseColor("#F7D8D6")); setStroke(dp(1), Color.parseColor("#D9A5A3")) }; setOnClickListener { openBrowser(this@renderAppInfo, url) } }; cell.addView(ksText("◉", 22f, K_RED, false)); cell.addView(ksText(n, 12.5f, K_INK).also { it.setPadding(0, dp(6), 0, 0) }); row.addView(cell, LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(4), dp(4), dp(4), dp(4)) }) }; grid.addView(row) }
    comm.addView(grid); comm.addView(ksText("商务咨询  合作、媒体、集成。  →", 13f, K_INK).also { it.setPadding(0, dp(8), 0, dp(2)); it.setOnClickListener { openBrowser(this, "mailto:mcajun87@users.noreply.github.com") } }); body.addView(KomiShadow(this, comm), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    for ((t, sub, url) in listOf(Triple("开源许可证", "应用使用的开源库。", "https://github.com/mcajun87/linux-native-apps"), Triple("隐私政策", "在 github-store.org 上查看。", "https://github.com/mcajun87/linux-native-apps"), Triple("GitHub 上的源代码", "查看此应用的源代码。", "https://github.com/mcajun87/linux-native-apps"))) {
        val c = ksCard(this, 12); val rr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val ic = ksText("⌘", 18f, K_RED).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(Color.parseColor("#F7D8D6")) } }; rr.addView(ic, LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(10) })
        val tx = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; tx.addView(ksText(t, 15f, K_INK)); tx.addView(ksText(sub, 12f, K_MUTED, false).also { it.setPadding(0, dp(3), 0, 0) }); rr.addView(tx, LinearLayout.LayoutParams(0, -2, 1f)); rr.addView(ksText("›", 20f, K_INK, false))
        c.addView(rr); c.setOnClickListener { openBrowser(this, url) }; body.addView(KomiShadow(this, c), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) })
    }
    val back = ksBtn(kt("返回码仓", "返回碼倉", "Back to Macang"), false); back.setOnClickListener { openRoot(0) }; body.addView(back, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
}
