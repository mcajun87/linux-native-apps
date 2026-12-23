package com.macang.client

import android.app.DownloadManager
import android.app.ProgressDialog
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextUtils
import android.text.style.BackgroundColorSpan
import android.text.style.ForegroundColorSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

// ================== JSON 小工具 ==================
fun JSONObject.s(k: String, d: String = ""): String = if (isNull(k)) d else optString(k, d)
fun JSONObject.ob(k: String): JSONObject? = if (isNull(k)) null else optJSONObject(k)
fun JSONObject.ar(k: String): JSONArray? = if (isNull(k)) null else optJSONArray(k)
fun JSONObject.lg(k: String): Long = optLong(k, 0L)
fun JSONObject.n(k: String): Int = optInt(k, 0)
fun JSONArray.objs(): List<JSONObject> = (0 until length()).mapNotNull { optJSONObject(it) }

// ================== 复用小控件 ==================
fun MainActivity.avatarView(seed: String, letter: String? = null, sizeDp: Int = 34, circle: Boolean = false): TextView {
    val ch = (letter?.takeIf { it.isNotBlank() } ?: seed.takeIf { it.isNotBlank() }?.first()?.uppercase() ?: "?").take(1)
    return TextView(this).apply {
        text = ch
        setTextColor(Color.WHITE)
        textSize = sizeDp * 0.42f
        typeface = AppFonts.get(this@avatarView, true)
        gravity = Gravity.CENTER
        includeFontPadding = false
        background = Ui.rounded(this@avatarView, U.avatarColor(seed), if (circle) sizeDp / 2f else sizeDp * 0.24f)
        layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
    }
}

fun MainActivity.card(padH: Int = 16, padV: Int = 14): LinearLayout {
    val l = Ui.vbox(this, padH, padV)
    l.background = Ui.rounded(this, pal.card, 24f, pal.border, 1f)
    l.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) }
    return l
}

fun MainActivity.chip(text: String, active: Boolean, onClick: () -> Unit): TextView {
    val t = Ui.label(this, text, 12.5f, if (active) pal.accent else pal.text2, active)
    t.setPadding(dp(14), dp(7), dp(14), dp(8))
    t.background = Ui.rounded(this, if (active) pal.accentSoft else pal.card, 100f, if (active) 0 else pal.border, 1f)
    t.isClickable = true
    t.setOnClickListener { onClick() }
    t.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(8) }
    return t
}

fun MainActivity.hscrollChips(): LinearLayout {
    val row = Ui.hbox(this)
    row.setPadding(0, 0, 0, 0)
    return row
}

fun MainActivity.chipsScroll(row: LinearLayout): HorizontalScrollView {
    val hs = HorizontalScrollView(this)
    hs.isHorizontalScrollBarEnabled = false
    hs.addView(row)
    return hs
}

fun MainActivity.pillText(text: String, fg: Int, bg: Int): TextView {
    val t = Ui.label(this, text, 11f, fg, true)
    t.setPadding(dp(8), dp(2), dp(8), dp(3))
    t.background = Ui.rounded(this, bg, 14f)
    return t
}

fun openBrowser(ctx: Context, url: String) {
    try { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } catch (_: Exception) {}
}

fun MainActivity.loginPrompt(container: LinearLayout, text: String) {
    container.removeAllViews()
    container.addView(Ui.spacer(this, 26))
    val ic = IconView(this, "user", pal.accent, 54f)
    ic.layoutParams = LinearLayout.LayoutParams(dp(54), dp(54)).apply { gravity = Gravity.CENTER_HORIZONTAL }
    container.addView(ic)
    container.addView(Ui.spacer(this, 10))
    val t = Ui.label(this, text, 15.5f, pal.text, true); t.gravity = Gravity.CENTER_HORIZONTAL; container.addView(t)
    container.addView(Ui.spacer(this, 6))
    val sub = Ui.label(this, "码仓是 GitHub 的全中文客户端。登录需要一个 GitHub 个人访问令牌，令牌只保存在本机。", 12.8f, pal.fgMuted(), false)
    sub.gravity = Gravity.CENTER_HORIZONTAL; sub.setLineSpacing(0f, 1.25f); container.addView(sub)
    container.addView(Ui.spacer(this, 16))
    val b = Ui.button(this, "使用 GitHub 令牌登录", 14f, Color.WHITE, pal.accent, 10f, 18, 11, true)
    b.layoutParams = LinearLayout.LayoutParams(-1, -2)
    b.setOnClickListener { showLoginDialog { render() } }
    container.addView(b)
    container.addView(Ui.spacer(this, 8))
    val b2 = Ui.button(this, "打开官方令牌页面", 13f, pal.text, pal.card, 10f, 18, 10, false, pal.border)
    b2.layoutParams = LinearLayout.LayoutParams(-1, -2)
    b2.setOnClickListener { openBrowser(this, "https://github.com/settings/tokens") }
    container.addView(b2)
    container.addView(Ui.spacer(this, 14))
    val card = card(14, 12)
    card.addView(Ui.label(this, "步骤", 13f, pal.text, true))
    card.addView(Ui.spacer(this, 4))
    card.addView(Ui.label(this, "1. 打开 github.com/settings/tokens，点击 Generate new token (classic)\n2. 勾选 repo 与 read:user，生成后复制令牌\n3. 回到码仓粘贴令牌即可登录", 12.5f, pal.fgMuted(), false).also { it.setLineSpacing(0f, 1.3f); Ui.fills(it) })
    container.addView(card)
}

// ================== 根页面 ==================
fun MainActivity.rootView(s: Scr.Root, g: Int): View {
    if (s.tab == 3) return komiStoreView(s, g)
    val col = Ui.vbox(this, 0, 0)
    when (s.tab) {
        0 -> officialHomeTab(col, g)
        1 -> officialInboxTab(col, g)
        2 -> officialExploreTab(col, g)
        3 -> buildStoreTab(col, g)
        4 -> buildMeTab(col)
    }
    return scrollPage(col)
}

// ---------- Tab 0 仓库 ----------
fun MainActivity.buildReposTab(col: LinearLayout, g: Int) {
    if (store.token().isBlank()) { loginPrompt(col, "登录 GitHub 后查看你的仓库"); return }
    col.addView(loadingView("正在加载仓库列表…"))
    bg({ Api.arr(this, "/user/repos?per_page=30&sort=updated&affiliation=owner,collaborator,organization_member") }) { arr, err ->
        col.removeAllViews()
        if (err != null || arr == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val all = arr.objs()
        val login = store.current()?.login ?: ""
        // 头部
        val head = Ui.hbox(this)
        head.addView(Ui.label(this, "@$login · ${all.size} 个仓库", 15f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
        head.addView(Ui.label(this, "更新于 ${U.fmtAgo(java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", java.util.Locale.US).apply { timeZone = java.util.TimeZone.getTimeZone("UTC") }.format(java.util.Date()))}", 11.5f, pal.fgMuted(), false))
        head.addView(Ui.hspace(this, 8))
        val rf = Ui.button(this, "刷新", 11.5f, pal.text, pal.card, 8f, 9, 5, false, pal.border)
        rf.setOnClickListener { refreshAll() }
        head.addView(rf)
        col.addView(head)
        col.addView(Ui.spacer(this, 10))
        // 过滤 chips
        val filters = listOf("all" to "全部", "public" to "公开", "private" to "私有", "archived" to "已归档")
        val frow = hscrollChips()
        for ((k, label) in filters) frow.addView(chip(label, repoFilter == k) { repoFilter = k; render() })
        col.addView(chipsScroll(frow))
        col.addView(Ui.spacer(this, 8))
        // 排序 chips
        val sorts = listOf("updated" to "最近更新", "stars" to "星标数", "name" to "名称")
        val srow = hscrollChips()
        srow.addView(Ui.label(this, "排序：", 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), dp(6), 0) })
        for ((k, label) in sorts) srow.addView(chip(label, repoSort == k) { repoSort = k; render() })
        col.addView(chipsScroll(srow))
        col.addView(Ui.spacer(this, 12))
        // 过滤+排序
        var list = all.filter {
            when (repoFilter) {
                "public" -> !it.optBoolean("private", false) && !it.optBoolean("archived", false)
                "private" -> it.optBoolean("private", false)
                "archived" -> it.optBoolean("archived", false)
                else -> !it.optBoolean("archived", false) || true
            }
        }
        list = when (repoSort) {
            "stars" -> list.sortedByDescending { it.lg("stargazers_count") }
            "name" -> list.sortedBy { it.s("name").lowercase() }
            else -> list
        }
        if (repoFilter == "all") {
            // 全部：公开、私有、已归档全部展示
        }
        col.addView(Ui.label(this, "仓库列表（${list.size}）", 12.5f, pal.fgMuted(), true))
        col.addView(Ui.spacer(this, 6))
        if (list.isEmpty()) col.addView(emptyView("没有符合条件的仓库", "换个筛选条件试试"))
        for (r in list) col.addView(repoRow(r) { openRepo(r.s("full_name")) })
    }
}

fun MainActivity.openRepo(full: String) {
    if (full.isBlank()) return
    store.addRecent(full)
    push(Scr.Repo(full))
}

fun MainActivity.repoRow(r: JSONObject, onClick: () -> Unit): View {
    val full = r.s("full_name")
    val owner = r.ob("owner")?.s("avatar_url").orEmpty()
    val v = Ui.hbox(this)
    v.setPadding(dp(14), dp(13), dp(14), dp(13))
    v.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) }
    v.addView(avatarView(full, r.s("name").take(1), 38, true))
    v.addView(Ui.hspace(this, 10))
    val c = Ui.vbox(this)
    c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
    val titleRow = Ui.hbox(this)
    val nm = Ui.label(this, r.s("name"), 15f, pal.text, true); nm.maxLines = 1; nm.ellipsize = TextUtils.TruncateAt.END
    titleRow.addView(nm, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(6) })
    if (r.optBoolean("private", false)) titleRow.addView(pillText("私有", pal.fgMuted(), if (pal.dark) 0xFF21262D.toInt() else 0xFFEFF1F3.toInt()))
    if (r.optBoolean("archived", false)) titleRow.addView(pillText("已归档", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt()))
    c.addView(titleRow)
    val lang = r.s("language")
    val desc = r.s("description")
    val parts = ArrayList<String>()
    parts.add(full)
    val lz = U.langZh(lang)
    if (lz.isNotBlank()) parts.add(lz)
    if (desc.isNotBlank()) parts.add(desc)
    val sub = Ui.label(this, parts.joinToString(" · "), 12f, pal.fgMuted(), false)
    sub.maxLines = 1; sub.ellipsize = TextUtils.TruncateAt.END
    c.addView(sub)
    if (r.has("updated_at") || r.has("pushed_at")) {
        c.addView(Ui.label(this, "更新于 ${U.fmtAgo(r.s("pushed_at").ifBlank { r.s("updated_at") })}", 11.5f, pal.fgMuted(), false))
    }
    v.addView(c)
    v.addView(Ui.hspace(this, 8))
    v.addView(Ui.label(this, "★ ${U.knum(r.lg("stargazers_count"))}", 12f, pal.fgMuted(), false))
    v.setOnClickListener { onClick() }
    return v
}

// ---------- Tab 1 云端 ----------
fun MainActivity.buildCloudTab(col: LinearLayout, g: Int) {
    if (store.token().isBlank()) { loginPrompt(col, "登录后查看云端首页"); return }
    col.addView(loadingView("正在加载云端首页…"))
    bg({
        val user = Api.obj(this, "/user")
        val rate = Api.obj(this, "/rate_limit").ob("resources")?.ob("core")
        var unread = 0
        try {
            val ns = Api.arr(this, "/notifications?per_page=25")
            unread = ns.objs().count { it.optBoolean("unread", true) }
        } catch (_: Exception) {}
        var events = JSONArray()
        try { events = Api.arr(this, "/users/${user.s("login")}/events/public?per_page=100") } catch (_: Exception) {}
        Triple(user, rate, Pair(unread, events))
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val r0 = res!!
        val (user, rate, pair) = r0
        val unread = pair.first
        val events = pair.second
        val login = user.s("login")
        // 标题
        val head = Ui.hbox(this)
        head.addView(Ui.label(this, "@$login", 17f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
        val rf = Ui.button(this, "刷新", 11.5f, pal.text, pal.card, 8f, 9, 5, false, pal.border)
        rf.setOnClickListener { refreshAll() }
        head.addView(rf)
        col.addView(head)
        col.addView(Ui.label(this, "云端首页 · 账号统计与近 30 天活跃", 12f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 10))
        // 5 格统计
        val stats = card(4, 12)
        val srow = Ui.hbox(this)
        val cells = listOf(
            U.fmtNum(user.lg("public_repos")) to "公开仓库",
            U.fmtNum(user.lg("total_private_repos")) to "私有仓库",
            U.fmtNum(user.lg("followers")) to "关注者",
            U.fmtNum(user.lg("following")) to "我的关注",
            (rate?.lg("remaining")?.let { U.fmtNum(it) } ?: "-") to "剩余额度",
        )
        for ((num, lab) in cells) {
            val c = Ui.vbox(this, 0, 2)
            c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
            c.gravity = Gravity.CENTER
            c.addView(Ui.label(this, num, 15.5f, pal.text, true))
            val l = Ui.label(this, lab, 10.5f, pal.fgMuted(), false); l.gravity = Gravity.CENTER; c.addView(l)
            srow.addView(c)
        }
        stats.addView(srow)
        col.addView(stats)
        // 未读通知
        val ncard = card(14, 12)
        val nrow = Ui.hbox(this)
        nrow.addView(avatarView("N", "知", 36))
        nrow.addView(Ui.hspace(this, 10))
        val nc = Ui.vbox(this)
        nc.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
        nc.addView(Ui.label(this, if (unread > 0) "$unread 条未读通知" else "通知", 14.5f, pal.text, true))
        nc.addView(Ui.label(this, "未读的 Issue、PR 与讨论", 12f, pal.fgMuted(), false))
        nrow.addView(nc)
        nrow.addView(IconView(this, "next", pal.fgMuted(), 18f))
        ncard.addView(nrow)
        ncard.setOnClickListener { push(Scr.Notifs) }
        col.addView(ncard)
        // 最近访问
        val rcard = card(14, 12)
        rcard.addView(Ui.label(this, "最近访问", 14.5f, pal.text, true))
        rcard.addView(Ui.spacer(this, 6))
        val recent = store.recent()
        if (recent.isEmpty()) rcard.addView(Ui.label(this, "暂无最近访问的仓库", 12f, pal.fgMuted(), false))
        for (full in recent.take(4)) {
            val row = Ui.hbox(this)
            row.setPadding(0, dp(5), 0, dp(5))
            row.addView(avatarView(full, full.substringAfter('/').take(1), 26))
            row.addView(Ui.hspace(this, 8))
            row.addView(Ui.label(this, full, 13.5f, pal.accent, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
            row.addView(IconView(this, "next", pal.fgMuted(), 16f))
            row.setOnClickListener { openRepo(full) }
            rcard.addView(row)
        }
        col.addView(rcard)
        // 近 30 天活跃
        val acard = card(14, 12)
        acard.addView(Ui.label(this, "近 30 天活跃", 14.5f, pal.text, true))
        acard.addView(Ui.spacer(this, 8))
        val days = ArrayList<String>()
        val counts = IntArray(30)
        val f = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US)
        val today = Calendar.getInstance()
        for (i in 29 downTo 0) {
            val c2 = Calendar.getInstance()
            c2.time = today.time
            c2.add(Calendar.DAY_OF_YEAR, -i)
            days.add(f.format(c2.time))
        }
        var pushCommits = 0; var evCount = 0
        for (ev in events.objs()) {
            val d = ev.s("created_at").take(10)
            val idx = days.indexOf(d)
            if (idx < 0) continue
            evCount++
            var cnt = 0
            if (ev.s("type") == "PushEvent") {
                val payload = ev.ob("payload")
                val cs = payload?.ar("commits")?.length() ?: 0
                cnt = if (cs > 0) cs else payload?.n("size") ?: 0
                if (cnt == 0) cnt = 1
                pushCommits += cnt
            }
            counts[idx] += if (cnt > 0) cnt else 1
        }
        val chart = BarChartView(this, pal, counts)
        chart.layoutParams = LinearLayout.LayoutParams(-1, dp(84))
        acard.addView(chart)
        acard.addView(Ui.spacer(this, 6))
        acard.addView(Ui.label(this, "30 天共推送 $pushCommits 次提交 · $evCount 条公开事件", 12f, pal.fgMuted(), false))
        col.addView(acard)
        // 分组行
        col.addView(sectionTitle("我的仓库"))
        col.addView(groupRow("book", "全部仓库", "共 ${user.lg("public_repos") + user.lg("total_private_repos")} 个仓库") { openRoot(0) })
        col.addView(groupRow("star", "我 Star 的仓库", "收藏的仓库都在这里") { hotTab = 1; openRoot(2) })
        col.addView(groupRow("code", "我的代码片段", "Gist 片段列表") { push(Scr.Gists) })
        col.addView(sectionTitle("发现"))
        col.addView(groupRow("flame", "全站热门", "GitHub 全站星标排行") { hotTab = 0; openRoot(2) })
        col.addView(sectionTitle("账号"))
        col.addView(groupRow("user", "我的 / 设置", "外观、接口与网络、存储、关于") { openRoot(3) })
    }
}

fun MainActivity.sectionTitle(t: String): View {
    val tv = Ui.label(this, t, 13.5f, pal.text, true)
    tv.setPadding(dp(2), dp(10), 0, dp(8))
    return tv
}

fun MainActivity.groupRow(icon: String, title: String, sub: String, onClick: () -> Unit): View {
    val v = Ui.hbox(this)
    v.setPadding(dp(14), dp(14), dp(14), dp(14))
    v.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) }
    val ic = IconView(this, icon, pal.accent, 21f)
    ic.background = Ui.rounded(this, pal.accentSoft, 12f)
    ic.setPadding(dp(9), dp(9), dp(9), dp(9))
    ic.layoutParams = LinearLayout.LayoutParams(dp(40), dp(40))
    v.addView(ic)
    v.addView(Ui.hspace(this, 12))
    val c = Ui.vbox(this)
    c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
    c.addView(Ui.label(this, title, 14f, pal.text, true))
    c.addView(Ui.label(this, sub, 11.8f, pal.fgMuted(), false))
    v.addView(c)
    v.addView(IconView(this, "next", pal.fgMuted(), 16f))
    v.setOnClickListener { onClick() }
    return v
}

class BarChartView(ctx: Context, private val p: Palette, private val data: IntArray) : View(ctx) {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat(); val h = height.toFloat()
        val n = data.size.coerceAtLeast(1)
        val gap = w * 0.012f
        val bw = (w - gap * (n - 1)) / n
        val max = (data.maxOrNull() ?: 0).coerceAtLeast(1)
        val baseY = h - 2f
        fill.color = p.border
        canvas.drawRect(0f, baseY - 1f, w, baseY, fill)
        for (i in 0 until n) {
            val v = data[i]
            val x = i * (bw + gap)
            val bh = (h - 8f) * v / max.toFloat()
            fill.color = if (v > 0) p.accent else p.border
            val top = if (v > 0) baseY - bh.coerceAtLeast(3f) else baseY - 2f
            canvas.drawRoundRect(RectF(x, top, x + bw, baseY), 2f, 2f, fill)
        }
    }
}

// ---------- Tab 2 热门 ----------
fun MainActivity.buildHotTab(col: LinearLayout, g: Int) {
    val tabs = listOf(0 to "全站热门", 1 to "我的星标", 2 to "我的仓库")
    val crow = hscrollChips()
    for ((k, label) in tabs) crow.addView(chip(label, hotTab == k) { hotTab = k; render() })
    col.addView(chipsScroll(crow))
    col.addView(Ui.spacer(this, 10))
    if (hotTab == 1 && store.token().isBlank()) { loginPrompt(col, "登录后查看你 Star 的仓库"); return }
    if (hotTab == 2 && store.token().isBlank()) { loginPrompt(col, "登录后查看我的仓库"); return }
    val body = Ui.vbox(this, 0, 0)
    col.addView(body, LinearLayout.LayoutParams(-1, -2))
    body.addView(loadingView(if (hotTab == 0) "正在加载全站热门排行…" else "正在加载…"))
    val g2 = gen
    Thread {
        var list: List<JSONObject>? = null
        var err: String? = null
        try {
            list = when (hotTab) {
                0 -> Api.obj(this, "/search/repositories?q=stars:%3E10000&sort=stars&order=desc&per_page=30").ar("items")?.objs() ?: emptyList()
                1 -> Api.arr(this, "/user/starred?per_page=30").objs()
                else -> Api.arr(this, "/user/repos?per_page=30&sort=updated").objs()
            }
        } catch (e: Exception) { err = e.message }
        runOnUiThread {
            if (g2 != gen) return@runOnUiThread
            body.removeAllViews()
            if (err != null || list == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@runOnUiThread }
            val items = list!!
            if (items.isEmpty()) { body.addView(emptyView("这里还没有内容", "换个分类看看")); return@runOnUiThread }
            items.forEachIndexed { idx, r ->
                body.addView(hotRow(r, if (hotTab == 0) idx else null) { openRepo(r.s("full_name")) })
            }
        }
    }.start()
}

fun MainActivity.hotRow(r: JSONObject, rank: Int?, onClick: () -> Unit): View {
    val full = r.s("full_name")
    val v = Ui.hbox(this)
    v.setPadding(dp(10), dp(10), dp(12), dp(10))
    v.background = Ui.rounded(this, pal.card, 12f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) }
    if (rank != null) {
        val color = when (rank) { 0 -> 0xFFD4A72C.toInt(); 1 -> 0xFF8B949E.toInt(); 2 -> 0xFFB5652A.toInt(); else -> pal.fgMuted() }
        val num = Ui.label(this, "${rank + 1}", 15f, color, true)
        num.gravity = Gravity.CENTER
        num.layoutParams = LinearLayout.LayoutParams(dp(30), -2)
        v.addView(num)
    }
    v.addView(avatarView(full, r.s("name").take(1), 32))
    v.addView(Ui.hspace(this, 10))
    val c = Ui.vbox(this)
    c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
    c.addView(Ui.label(this, r.s("name"), 14.5f, pal.text, true).also { it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
    val parts = ArrayList<String>()
    parts.add(full)
    val lz = U.langZh(r.s("language"))
    if (lz.isNotBlank()) parts.add(lz)
    val desc = r.s("description")
    if (desc.isNotBlank()) parts.add(desc)
    val sub = Ui.label(this, parts.joinToString(" · "), 12f, pal.fgMuted(), false)
    sub.maxLines = 1; sub.ellipsize = TextUtils.TruncateAt.END
    c.addView(sub)
    c.addView(Ui.label(this, "更新于 ${U.fmtAgo(r.s("pushed_at").ifBlank { r.s("updated_at") })}", 11.2f, pal.fgMuted(), false))
    v.addView(c)
    v.addView(Ui.hspace(this, 8))
    v.addView(Ui.label(this, "★ ${U.knum(r.lg("stargazers_count"))}", 12f, pal.fgMuted(), false))
    v.setOnClickListener { onClick() }
    return v
}

// ---------- Tab 3 软件商店 ----------
fun assetKind(name: String): String {
    val n = name.lowercase()
    return when {
        n.endsWith(".apk") || n.endsWith(".aab") || n.endsWith(".xapk") || n.endsWith(".apks") -> "android"
        n.endsWith(".exe") || n.endsWith(".msi") || n.endsWith(".msix") || n.endsWith(".msixbundle") -> "windows"
        n.endsWith(".deb") || n.endsWith(".rpm") || n.endsWith(".appimage") -> "linux"
        n.endsWith(".ipa") -> "ios"
        n.endsWith(".dmg") || n.endsWith(".pkg") -> "macos"
        n.endsWith(".zip") || n.endsWith(".7z") || n.endsWith(".tar.gz") || n.endsWith(".tgz") -> "archive"
        else -> "other"
    }
}

fun assetKindLabel(kind: String): String = when (kind) {
    "android" -> "Android"
    "windows" -> "Windows"
    "linux" -> "Linux"
    "ios" -> "iOS"
    "macos" -> "macOS"
    "archive" -> "压缩包"
    else -> "文件"
}

fun MainActivity.storeSearchSpec(): Triple<String, String, String> {
    val q = storeQuery.trim()
    if (q.isNotBlank()) return Triple("$q in:name,description,readme", "stars", "搜索：$q")
    return when (storeKind) {
        1 -> Triple("topic:desktop-app pushed:>2025-06-01 archived:false", "updated", "最近更新")
        2 -> Triple("topic:android-app stars:>100 archived:false", "stars", "安卓应用")
        3 -> Triple("topic:windows-app stars:>100 archived:false", "stars", "Windows 软件")
        4 -> Triple("topic:linux-app stars:>100 archived:false", "stars", "Linux 软件")
        5 -> Triple("topic:ios-app stars:>100 archived:false", "stars", "iOS 软件")
        else -> Triple("topic:desktop-app stars:>300 archived:false", "stars", "热门推荐")
    }
}

fun MainActivity.downloadAsset(url: String, name: String) {
    try {
        if (url.isBlank()) { toast("没有下载地址"); return }
        val dm = getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
        val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "download.bin" }
        val req = DownloadManager.Request(Uri.parse(url))
            .setTitle(safe)
            .setDescription("正在从 GitHub 下载")
            .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
            .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, safe)
            .setAllowedOverMetered(true)
            .setAllowedOverRoaming(true)
        dm.enqueue(req)
        toast("已加入系统下载：$safe")
    } catch (e: Exception) {
        try { openBrowser(this, url); toast("已转到浏览器下载") }
        catch (_: Exception) { toast("下载失败：${e.message ?: "未知错误"}") }
    }
}

fun MainActivity.buildStoreTab(col: LinearLayout, g: Int) {
    val head = Ui.hbox(this)
    head.addView(Ui.label(this, "GitHub 软件商店", 18f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
    head.addView(pillText("开源客户端", pal.accent, pal.accentSoft))
    col.addView(head)
    col.addView(Ui.label(this, "发现 GitHub 上可下载的 Windows / Android / Linux / iOS 软件；安装前请核对项目来源与许可证。", 12.2f, pal.fgMuted(), false).also { it.setLineSpacing(0f, 1.25f) })
    col.addView(Ui.spacer(this, 10))

    val srow = Ui.hbox(this)
    val act = this
    val input = EditText(this).apply {
        hint = "搜索软件名、关键词或仓库 owner/repo"
        setText(storeQuery)
        setTextSize(14f); setTextColor(pal.text); setHintTextColor(pal.fgMuted())
        setSingleLine(true)
        inputType = android.text.InputType.TYPE_CLASS_TEXT
        background = Ui.rounded(act, pal.sidebar, 12f, pal.border, 1f)
        setPadding(dp(12), dp(9), dp(12), dp(9))
    }
    srow.addView(input, LinearLayout.LayoutParams(0, -2, 1f))
    srow.addView(Ui.hspace(this, 8))
    val go = Ui.button(this, "搜索", 13f, Color.WHITE, pal.accent, 12f, 14, 9, true)
    go.setOnClickListener {
        storeQuery = input.text.toString().trim()
        render()
    }
    srow.addView(go)
    col.addView(srow)
    col.addView(Ui.spacer(this, 10))

    val kinds = listOf(0 to "热门推荐", 1 to "最近更新", 2 to "安卓 APK", 3 to "Windows", 4 to "Linux", 5 to "iOS")
    val krow = hscrollChips()
    for ((k, label) in kinds) krow.addView(chip(label, storeQuery.isBlank() && storeKind == k) { storeKind = k; storeQuery = ""; render() })
    col.addView(chipsScroll(krow))
    col.addView(Ui.spacer(this, 10))

    val body = Ui.vbox(this, 0, 0)
    col.addView(body, LinearLayout.LayoutParams(-1, -2))
    body.addView(loadingView("正在发现可下载的开源软件…"))
    val (q, sort, title) = storeSearchSpec()
    val g2 = gen
    Thread {
        var obj: JSONObject? = null; var err: String? = null
        try { obj = Api.obj(this, "/search/repositories?q=${Net.urlEnc(q)}&sort=${Net.urlEnc(sort)}&order=desc&per_page=30") }
        catch (e: Exception) { err = e.message }
        runOnUiThread {
            if (g2 != gen) return@runOnUiThread
            body.removeAllViews()
            if (err != null || obj == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@runOnUiThread }
            val items = obj.ar("items")?.objs() ?: emptyList()
            val total = obj.lg("total_count")
            body.addView(Ui.label(this, "$title · 共 $total 个结果（显示前 ${items.size} 个）", 12.3f, pal.fgMuted(), true))
            body.addView(Ui.spacer(this, 8))
            if (items.isEmpty()) { body.addView(emptyView("没有找到可下载软件", "换个关键词或分类试试")); return@runOnUiThread }
            for (r in items) body.addView(storeRow(r) { push(Scr.StoreApp(r.s("full_name"))) })
        }
    }.start()
}

fun MainActivity.storeRow(r: JSONObject, onClick: () -> Unit): View {
    val full = r.s("full_name")
    val v = Ui.vbox(this, 14, 13)
    v.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) }
    val top = Ui.hbox(this)
    top.addView(avatarView(full, r.s("name").take(1), 34, true))
    top.addView(Ui.hspace(this, 10))
    val tc = Ui.vbox(this)
    tc.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
    val nm = Ui.label(this, r.s("name"), 15f, pal.text, true); nm.maxLines = 1; nm.ellipsize = TextUtils.TruncateAt.END
    tc.addView(nm)
    val ow = Ui.label(this, r.s("full_name").substringBefore("/") + " · ★ " + U.knum(r.lg("stargazers_count")), 11.8f, pal.fgMuted(), false)
    tc.addView(ow)
    top.addView(tc)
    top.addView(IconView(this, "next", pal.fgMuted(), 16f))
    v.addView(top)
    val desc = r.s("description")
    if (desc.isNotBlank()) {
        val dt = Ui.label(this, desc, 12.8f, pal.text2, false); dt.maxLines = 2; dt.ellipsize = TextUtils.TruncateAt.END
        v.addView(dt)
    }
    val meta = Ui.hbox(this)
    val lz = U.langZh(r.s("language"))
    if (lz.isNotBlank()) meta.addView(pillText(lz, pal.accent, pal.accentSoft))
    if (meta.childCount > 0) meta.addView(Ui.hspace(this, 6))
    val topics = r.ar("topics")
    if (topics != null) {
        var n = 0
        for (t in 0 until minOf(2, topics.length())) {
            val tx = topics.optString(t).trim()
            if (tx.isNotBlank()) { meta.addView(pillText(tx, pal.fgMuted(), pal.card2)); meta.addView(Ui.hspace(this, 6)); n++ }
        }
        if (n == 0) meta.addView(Ui.label(this, "更新于 ${U.fmtAgo(r.s("pushed_at"))}", 11.2f, pal.fgMuted(), false))
    }
    v.addView(meta)
    v.setOnClickListener { onClick() }
    return v
}

fun MainActivity.storeAppView(s: Scr.StoreApp, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在读取软件发布信息…"))
    val page = scrollPage(col)
    bg({
        val repo = Api.obj(this, "/repos/${s.full}")
        val rels = try { Api.arr(this, "/repos/${s.full}/releases?per_page=10") } catch (_: Exception) { JSONArray() }
        Pair(repo, rels)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val repo = res.first; val rels = res.second
        val head = Ui.hbox(this)
        head.addView(avatarView(s.full, repo.s("name").take(1), 42, true))
        head.addView(Ui.hspace(this, 12))
        val hc = Ui.vbox(this)
        hc.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
        hc.addView(Ui.label(this, repo.s("name").ifBlank { s.full.substringAfter("/") }, 18f, pal.text, true))
        hc.addView(Ui.label(this, s.full, 12.2f, pal.fgMuted(), false))
        head.addView(hc)
        col.addView(head)
        col.addView(Ui.spacer(this, 10))
        val desc = repo.s("description")
        if (desc.isNotBlank()) {
            val dt = Ui.label(this, desc, 13.5f, pal.text, false); dt.setLineSpacing(0f, 1.25f); Ui.fills(dt); col.addView(dt)
            col.addView(Ui.spacer(this, 8))
        }
        val stat = Ui.hbox(this)
        stat.addView(pillText("★ ${U.knum(repo.lg("stargazers_count"))}", pal.accent, pal.accentSoft))
        stat.addView(Ui.hspace(this, 6))
        stat.addView(pillText("${U.knum(repo.lg("forks_count"))} 复刻", pal.fgMuted(), pal.card2))
        val lz = U.langZh(repo.s("language"))
        if (lz.isNotBlank()) { stat.addView(Ui.hspace(this, 6)); stat.addView(pillText(lz, pal.fgMuted(), pal.card2)) }
        col.addView(stat)
        col.addView(Ui.spacer(this, 8))
        val topics = repo.ar("topics")
        if (topics != null && topics.length() > 0) {
            val tr = hscrollChips()
            for (i in 0 until minOf(8, topics.length())) {
                val tx = topics.optString(i).trim()
                if (tx.isNotBlank()) tr.addView(pillText("# $tx", pal.fgMuted(), pal.card2).also { it.setPadding(dp(10), dp(4), dp(10), dp(5)); it.setBackgroundColor(Color.TRANSPARENT) })
            }
            col.addView(chipsScroll(tr))
            col.addView(Ui.spacer(this, 8))
        }
        val brow = Ui.hbox(this)
        val open = Ui.button(this, "在浏览器打开仓库", 12.5f, pal.text, pal.card, 10f, 12, 7, true, pal.border)
        open.setOnClickListener { openBrowser(this, repo.s("html_url", "https://github.com/${s.full}")) }
        brow.addView(open)
        brow.addView(Ui.hspace(this, 8))
        val rf = Ui.button(this, "刷新", 12.5f, pal.text, pal.card, 10f, 12, 7, true, pal.border)
        rf.setOnClickListener { refreshAll() }
        brow.addView(rf)
        col.addView(brow)
        col.addView(Ui.spacer(this, 12))

        if (rels.length() == 0) {
            col.addView(emptyView("暂无可下载版本", "该仓库没有发布 Release；仍可打开仓库查看源码与安装说明"))
            return@bg
        }
        col.addView(Ui.label(this, "发布版本（${rels.length()}）", 13f, pal.fgMuted(), true))
        col.addView(Ui.spacer(this, 6))
        rels.objs().forEachIndexed { idx, r ->
            val rc = Ui.vbox(this, 14, 12)
            rc.background = Ui.rounded(this, pal.card, 18f, pal.border, 1f)
            rc.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) }
            val rh = Ui.hbox(this)
            rh.addView(Ui.label(this, r.s("name").ifBlank { r.s("tag_name") }, 15.5f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
            if (idx == 0 && !r.optBoolean("draft", false)) rh.addView(pillText("最新", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()))
            if (r.optBoolean("prerelease", false)) { rh.addView(Ui.hspace(this, 6)); rh.addView(pillText("预发布", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt())) }
            rc.addView(rh)
            rc.addView(Ui.label(this, "发布于 ${U.fmtAgo(r.s("published_at").ifBlank { r.s("created_at") })} · ${r.s("tag_name")}", 11.8f, pal.fgMuted(), false))
            val body = U.mdToPlain(r.s("body"))
            if (body.isNotBlank()) {
                rc.addView(Ui.spacer(this, 6))
                val tv = Ui.label(this, body.take(3500), 12.8f, pal.text2, false)
                tv.setLineSpacing(dp(2).toFloat(), 1.2f); tv.setTextIsSelectable(true); Ui.fills(tv); rc.addView(tv)
            }
            val assetsArr = r.ar("assets")?.objs() ?: emptyList()
            if (assetsArr.isNotEmpty()) {
                rc.addView(Ui.spacer(this, 8))
                rc.addView(Ui.label(this, "下载文件（${assetsArr.size}）· 已按当前 Android 系统优先排序", 12f, pal.fgMuted(), true))
                val sorted = assetsArr.sortedWith(compareByDescending<JSONObject> { assetKind(it.s("name")) == "android" }.thenByDescending { it.lg("download_count") })
                for (a in sorted) {
                    val aname = a.s("name")
                    val kind = assetKind(aname)
                    val row = Ui.hbox(this)
                    row.setPadding(dp(8), dp(8), dp(8), dp(8))
                    row.background = Ui.rounded(this, if (kind == "android") pal.accentSoft else pal.card2, 12f)
                    row.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(6) }
                    row.addView(IconView(this, "download", if (kind == "android") pal.accent else pal.fgMuted(), 18f))
                    row.addView(Ui.hspace(this, 8))
                    val ac = Ui.vbox(this)
                    ac.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
                    val an = Ui.label(this, aname, 12.8f, if (kind == "android") pal.accent else pal.text, true)
                    an.maxLines = 1; an.ellipsize = TextUtils.TruncateAt.END
                    ac.addView(an)
                    ac.addView(Ui.label(this, "${assetKindLabel(kind)} · ${U.fmtBytes(a.lg("size"))} · ${U.fmtNum(a.lg("download_count"))} 次下载", 11.2f, pal.fgMuted(), false))
                    row.addView(ac)
                    row.addView(Ui.hspace(this, 6))
                    row.addView(pillText(if (kind == "android") "下载 APK" else "下载", if (kind == "android") Color.WHITE else pal.text, if (kind == "android") pal.accent else pal.card))
                    val url = a.s("browser_download_url")
                    row.setOnClickListener { downloadAsset(url, aname) }
                    rc.addView(row)
                }
            }
            col.addView(rc)
        }
    }
    return page
}

// ---------- Tab 3 我的 ----------
fun MainActivity.buildMeTab(col: LinearLayout) {
    // 账号卡
    val acc = store.current()
    val acard = card(14, 14)
    if (acc != null && store.token().isNotBlank()) {
        val row = Ui.hbox(this)
        row.addView(avatarView(acc.login, acc.login.take(1), 46, true))
        row.addView(Ui.hspace(this, 12))
        val c = Ui.vbox(this)
        c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
        val displayName = if (acc.name.isNotBlank() && acc.name != "null") acc.name else acc.login
        c.addView(Ui.label(this, displayName, 16f, pal.text, true))
        c.addView(Ui.label(this, "@${acc.login} · 已登录", 12.5f, pal.fgMuted(), false))
        row.addView(c)
        row.addView(pillText("已登录", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()))
        acard.addView(row)
        acard.addView(Ui.spacer(this, 12))
        val brow = Ui.hbox(this)
        val sw = Ui.button(this, "切换 / 添加账号", 12.5f, pal.accent, pal.accentSoft, 9f, 12, 7, true)
        sw.setOnClickListener { showLoginDialog { render() } }
        brow.addView(sw)
        brow.addView(Ui.hspace(this, 8))
        val out = Ui.button(this, "退出登录", 12.5f, pal.red, pal.card, 9f, 12, 7, true, pal.border)
        out.setOnClickListener {
            store.removeAccount(acc.login); Api.clearCache(); render()
        }
        brow.addView(out)
        acard.addView(brow)
    } else {
        acard.addView(Ui.label(this, "未登录", 15.5f, pal.text, true))
        acard.addView(Ui.label(this, "登录 GitHub 后可以查看仓库、云端统计、通知等", 12.5f, pal.fgMuted(), false))
        acard.addView(Ui.spacer(this, 10))
        val b = Ui.button(this, "使用 GitHub 令牌登录", 13.5f, Color.WHITE, pal.accent, 9f, 14, 9, true)
        b.setOnClickListener { showLoginDialog { render() } }
        acard.addView(b)
    }
    col.addView(acard)

    // GitHub 与商店的全部设置直接放在「我的」，不单独进入设置页
    col.addView(sectionTitle("GitHub 设置"))
    val gh = card(14, 2)
    fun ghRow(title: String, sub: String = "", onClick: () -> Unit) {
        val r = Ui.hbox(this); r.setPadding(0, dp(12), 0, dp(12))
        val cc = Ui.vbox(this); cc.addView(Ui.label(this, title, 14.5f, pal.text, false))
        if (sub.isNotBlank()) cc.addView(Ui.label(this, sub, 12f, pal.fgMuted(), false).also { it.setPadding(0, dp(3), 0, 0) })
        r.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(Ui.label(this, "›", 19f, pal.fgMuted(), false)); r.setOnClickListener { onClick() }
        gh.addView(r); val d = View(this); d.setBackgroundColor(pal.border); gh.addView(d, LinearLayout.LayoutParams(-1, dp(1)))
    }
    ghRow("通知选项", "通知与 Inbox 显示方式") { push(Scr.OfficialPage("notifications")) }
    ghRow("代码选项", "字体大小、主题与代码显示") { push(Scr.OfficialPage("codeoptions")) }
    ghRow("语言", "应用显示语言") { ogLanguageSheet() }
    ghRow("帐户", "切换、添加或移除 GitHub 帐户") { push(Scr.OfficialPage("accounts")) }
    ghRow("应用锁定", "使用设备凭据锁定应用") { push(Scr.OfficialPage("applock")) }
    ghRow("Copilot", "Copilot Free 订阅与用量") { push(Scr.OfficialPage("copilot")) }
    ghRow("隐私策略和分析", "故障报告、分析开关与隐私说明") { push(Scr.OfficialPage("privacy")) }
    ghRow("开源库", "使用的开源组件与许可证") { push(Scr.OfficialPage("licenses")) }
    ghRow("分享反馈", "前往 GitHub 反馈问题") { openBrowser(this, "https://github.com/mcajun87/linux-native-apps/issues") }
    ghRow("获取帮助", "GitHub 帮助文档") { openBrowser(this, "https://docs.github.com") }
    ghRow("服务条款", "GitHub 服务条款") { openBrowser(this, "https://docs.github.com/site-policy/github-terms/github-terms-of-service") }
    col.addView(gh)

    col.addView(sectionTitle("商店设置"))
    val st = card(14, 2)
    fun storeRow(title: String, value: String, pick: () -> Unit) {
        val r = Ui.hbox(this); r.setPadding(0, dp(12), 0, dp(12))
        r.addView(Ui.label(this, title, 14.5f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
        r.addView(Ui.label(this, value, 13f, pal.accent, false)); r.addView(Ui.label(this, "  ›", 18f, pal.fgMuted(), false))
        r.setOnClickListener { pick() }; st.addView(r); val d = View(this); d.setBackgroundColor(pal.border); st.addView(d, LinearLayout.LayoutParams(-1, dp(1)))
    }
    fun pick(title: String, opts: List<String>, cur: String, onPick: (String) -> Unit) {
        android.app.AlertDialog.Builder(this).setTitle(title).setItems(opts.toTypedArray()) { _, w -> onPick(opts[w]); render() }.show()
    }
    val platforms = listOf("Android", "Windows", "macOS", "Linux", "所有平台")
    val cats = listOf("全部", "人工智能", "隐私", "网络", "媒体", "社交", "阅读", "工具")
    storeRow("默认平台", ksStr("platform", "Android")) { pick("默认平台", platforms, ksStr("platform", "Android")) { ksSetStr("platform", it) } }
    storeRow("默认分类", ksStr("cat", "全部")) { pick("默认分类", cats, ksStr("cat", "全部")) { ksSetStr("cat", it) } }
    storeRow("卡片布局", if (ksStr("layout", "list") == "grid") "网格" else "列表") { pick("卡片布局", listOf("列表", "网格"), "") { ksSetStr("layout", if (it == "网格") "grid" else "list") } }
    storeRow("商店语言", when (ksStr("lang", "zh")) { "en" -> "English"; "tw" -> "繁體中文"; else -> "简体中文" }) { pick("商店语言", listOf("简体中文", "繁體中文", "English"), "") { ksSetStr("lang", when (it) { "繁體中文" -> "tw"; "English" -> "en"; else -> "zh" }) } }
    storeRow("清空商店收藏", "${ksList("favs").size} 个") { ksSaveList("favs", emptyList()); toast("已清空商店收藏"); render() }
    storeRow("清空最近查看", "${ksList("recent").size} 条") { ksSaveList("recent", emptyList()); toast("已清空最近查看"); render() }
    col.addView(st)

    // 外观
    col.addView(sectionTitle("外观"))
    val tcard = card(14, 6)
    val themes = listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统")
    for ((k, label) in themes) {
        val row = Ui.hbox(this)
        row.setPadding(0, dp(10), 0, dp(10))
        row.addView(Ui.label(this, label, 14f, pal.text, false).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
        if (store.theme == k) row.addView(IconView(this, "check", pal.accent, 18f))
        row.setOnClickListener { store.theme = k; recreate() }
        tcard.addView(row)
    }
    val dynrow = Ui.hbox(this)
    dynrow.setPadding(0, dp(10), 0, dp(10))
    dynrow.addView(Ui.label(this, "Material You 动态取色（Android 12+）", 13.5f, pal.text, false).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
    dynrow.addView(Ui.label(this, if (store.dynamicColor) "已开启" else "已关闭", 12.5f, if (store.dynamicColor) pal.accent else pal.fgMuted(), true))
    dynrow.setOnClickListener { store.dynamicColor = !store.dynamicColor; recreate() }
    tcard.addView(dynrow)
    col.addView(tcard)

    // 接口与网络
    col.addView(sectionTitle("接口与网络"))
    val ncard = card(14, 12)
    ncard.addView(kv("API 地址", store.apiBase))
    ncard.addView(kv("上传地址", store.uploadBase))
    ncard.addView(kv("请求超时", "${store.timeoutSec} 秒"))
    ncard.addView(Ui.spacer(this, 8))
    val edit = Ui.button(this, "修改接口设置", 12.5f, pal.text, pal.card, 9f, 12, 7, true, pal.border)
    edit.setOnClickListener { endpointDialog() }
    ncard.addView(edit, LinearLayout.LayoutParams(-1, -2))
    col.addView(ncard)

    // 存储
    col.addView(sectionTitle("存储"))
    val scard = card(14, 12)
    scard.addView(kv("最近访问记录", "${store.recent().size} 条"))
    scard.addView(kv("账号数量", "${store.accounts().size} 个（令牌仅保存在本机）"))
    scard.addView(Ui.spacer(this, 8))
    val clr = Ui.button(this, "清除最近访问记录", 12.5f, pal.red, pal.card, 9f, 12, 7, true, pal.border)
    clr.setOnClickListener { store.clearRecent(); toast("已清除最近访问记录"); render() }
    scard.addView(clr, LinearLayout.LayoutParams(-1, -2))
    col.addView(scard)

    // 退出软件（仅关闭应用，不包含任何系统电源动作）
    col.addView(sectionTitle("应用"))
    val exit = Ui.button(this, "退出软件", 13.5f, pal.red, pal.card, 18f, 14, 10, true, pal.border)
    exit.setOnClickListener {
        Api.clearCache()
        finishAffinity()
    }
    col.addView(exit)
    col.addView(Ui.label(this, "仅关闭码仓；不会执行关机、重启、睡眠或锁屏。", 11.8f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, 0) })

    // 关于
    col.addView(sectionTitle("关于"))
    val about = card(14, 12)
    about.addView(Ui.label(this, "码仓 v5.32.2 · 原生安卓版", 14f, pal.text, true))
    about.addView(Ui.spacer(this, 3))
    about.addView(Ui.label(this, "Kotlin + Android Framework 视图自绘，不内嵌 WebView / 不使用 AndroidX / Compose。数据来自 GitHub REST API。界面与功能对标上游码仓（A-9420/zh-github，MIT 许可）；采用澎湃 4 骨架 + Material You 3 / M3 Expressive 圆角与色调，随包分发开源思源黑体 CN，并支持 Android 12+ 动态取色，并内置 GitHub 软件商店。", 12.3f, pal.fgMuted(), false).also { it.setLineSpacing(0f, 1.25f); Ui.fills(it) })
    about.addView(Ui.spacer(this, 8))
    val brow = Ui.hbox(this)
    val b1 = Ui.button(this, "上游项目", 12f, pal.accent, pal.accentSoft, 8f, 10, 6, true)
    b1.setOnClickListener { openBrowser(this, "https://github.com/A-9420/zh-github") }
    brow.addView(b1); brow.addView(Ui.hspace(this, 8))
    val b2 = Ui.button(this, "令牌页面", 12f, pal.accent, pal.accentSoft, 8f, 10, 6, true)
    b2.setOnClickListener { openBrowser(this, "https://github.com/settings/tokens") }
    brow.addView(b2)
    about.addView(brow)
    col.addView(about)
    col.addView(Ui.spacer(this, 8))
    val foot = Ui.label(this, "码仓 v5.32.2 · 原生安卓版（Kotlin 自绘视图）· 数据来自 GitHub", 11.5f, pal.fgMuted(), false)
    foot.gravity = Gravity.CENTER_HORIZONTAL
    col.addView(foot)
}

fun MainActivity.kv(k: String, v: String): View {
    val row = Ui.hbox(this)
    row.setPadding(0, dp(3), 0, dp(3))
    row.addView(Ui.label(this, k, 13f, pal.fgMuted(), false).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
    val tv = Ui.label(this, v, 12.5f, pal.text, false); tv.gravity = Gravity.END
    row.addView(tv)
    return row
}

fun MainActivity.endpointDialog() {
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "接口与网络设置", 16f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val api = field(store.apiBase); box.addView(api); box.addView(Ui.spacer(this, 8))
    val up = field(store.uploadBase); box.addView(up); box.addView(Ui.spacer(this, 8))
    val to = field("超时秒数，默认 25"); to.setText(store.timeoutSec.toString()); box.addView(to)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("保存", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val a = api.text.toString().trim(); if (a.isNotBlank() && a.startsWith("http")) store.apiBase = a
            val u = up.text.toString().trim(); if (u.isNotBlank() && u.startsWith("http")) store.uploadBase = u
            val t = to.text.toString().trim().toIntOrNull(); if (t != null && t in 5..120) store.timeoutSec = t
            Api.clearCache(); dlg.dismiss(); toast("已保存接口设置"); render()
        }
    }
    dlg.show()
}

// ================== 仓库详情 ==================
fun encPath(p: String): String = p.split("/").filter { it.isNotEmpty() }.joinToString("/") { Net.urlEnc(it) }

fun MainActivity.repoView(s: Scr.Repo, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载仓库…"))
    val page = scrollPage(col)
    bg({
        val repo = Api.obj(this, "/repos/${s.full}", fresh = false)
        val ref = s.branch ?: repo.s("default_branch", "main")
        val rels = try { Api.arr(this, "/repos/${s.full}/releases?per_page=100") } catch (_: Exception) { JSONArray() }
        val contribs = try { Api.arr(this, "/repos/${s.full}/contributors?per_page=100") } catch (_: Exception) { JSONArray() }
        arrayOf<Any>(repo, ref, rels, contribs)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val repo = res[0] as JSONObject; val ref = res[1] as String; val rels = res[2] as JSONArray; val contribs = res[3] as JSONArray
        val latest = rels.objs().firstOrNull()
        val name = repo.s("name")
        // 标题行
        val row = Ui.hbox(this)
        val nameTv = Ui.label(this, name, 21f, pal.text, true)
        nameTv.maxLines = 1; nameTv.ellipsize = TextUtils.TruncateAt.END
        row.addView(nameTv, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
        if (repo.optBoolean("private", false)) row.addView(pillText("私有仓库", pal.fgMuted(), pal.card2))
        else row.addView(pillText("公开仓库", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()))
        if (repo.optBoolean("archived", false)) { row.addView(Ui.hspace(this, 6)); row.addView(pillText("已归档", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt())) }
        col.addView(row)
        val ownerTv = Ui.label(this, s.full, 12.5f, pal.fgMuted(), false)
        ownerTv.maxLines = 1; ownerTv.ellipsize = TextUtils.TruncateAt.END
        col.addView(ownerTv)
        col.addView(Ui.spacer(this, 6))
        val desc = repo.s("description")
        if (desc.isNotBlank()) {
            val dt = Ui.label(this, desc, 13.8f, pal.text, false); dt.setLineSpacing(0f, 1.22f); Ui.fills(dt); col.addView(dt)
            col.addView(Ui.spacer(this, 8))
        }
        val lz = U.langZh(repo.s("language"))
        val stat = "★ ${U.knum(repo.lg("stargazers_count"))} 个星标 · ${U.fmtNum(repo.lg("forks_count"))} 个复刻" + if (lz.isNotBlank()) " · $lz" else ""
        col.addView(Ui.label(this, stat, 12.5f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 8))
        // 操作按钮行（对标 GitHub 官方 App：标星 + 复刻 + 通知）
        val brow = Ui.hbox(this)
        val starBtn = Ui.button(this, if (s.starred == 1) "★ 已星标" else "☆ 标星", 13f, pal.text, pal.card, 12f, 11, 8, true, pal.border)
        starBtn.setOnClickListener {
            if (store.token().isBlank()) { showLoginDialog { render() }; return@setOnClickListener }
            val wantStar = s.starred != 1
            bg({
                Api.call(this, if (wantStar) "PUT" else "DELETE", "/user/starred/${s.full}")
                wantStar
            }) { ok, e ->
                if (e != null) toast(e) else {
                    s.starred = if (ok == true) 1 else 0
                    starBtn.text = if (s.starred == 1) "★ 已星标" else "☆ 标星"
                    toast(if (s.starred == 1) "已标星 ${s.full}" else "已取消标星")
                }
            }
        }
        brow.addView(starBtn, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
        val forkBtn = Ui.button(this, "⑂", 16f, pal.text, pal.card, 12f, 12, 7, true, pal.border)
        forkBtn.setOnClickListener {
            if (store.token().isBlank()) { showLoginDialog { render() }; return@setOnClickListener }
            bg({ Api.send(this, "POST", "/repos/${s.full}/forks"); true }) { _, e -> toast(e ?: "已发起复刻，稍后可在你的仓库中看到") }
        }
        brow.addView(forkBtn, LinearLayout.LayoutParams(dp(52), -2).apply { marginEnd = dp(8) })
        val bellBtn = Ui.button(this, "🔔", 14f, pal.text, pal.card, 12f, 12, 7, true, pal.border)
        bellBtn.setOnClickListener {
            if (store.token().isBlank()) { showLoginDialog { render() }; return@setOnClickListener }
            bg({ Api.send(this, "PUT", "/repos/${s.full}/subscription"); true }) { _, e -> toast(e ?: "已开启仓库通知") }
        }
        brow.addView(bellBtn, LinearLayout.LayoutParams(dp(52), -2))
        col.addView(brow)
        col.addView(Ui.spacer(this, 12))
        // 仓库信息分组（议题 / 拉取请求 / 操作 / 智能体 / 发行版 / 贡献者 / 关注者 / 许可）
        val nav = card(6, 6)
        fun navRow(parent: LinearLayout, glyph: String, color: Int, label: String, count: String, tabKey: String, action: () -> Unit) {
            val r = Ui.hbox(this); r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(8), dp(9), dp(8), dp(9))
            r.background = Ui.rounded(this, if (tabKey.isNotBlank() && s.tab == tabKey) pal.card2 else pal.card, 12f)
            val ic = TextView(this); ic.text = glyph; ic.textSize = 14f; ic.gravity = Gravity.CENTER; ic.setTextColor(Color.WHITE); ic.background = Ui.rounded(this, color, 9f)
            r.addView(ic, LinearLayout.LayoutParams(dp(34), dp(34)).apply { marginEnd = dp(12) })
            r.addView(Ui.label(this, label, 15f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
            if (count.isNotBlank()) r.addView(Ui.label(this, count, 14f, pal.fgMuted(), false))
            r.setOnClickListener { action() }
            parent.addView(r, LinearLayout.LayoutParams(-1, -2))
        }
        val gCount = repo.lg("open_issues_count").toString()
        navRow(nav, "◎", 0xFF2DA44E.toInt(), "议题", gCount, "") { push(Scr.Issues(s.full, false)) }
        navRow(nav, "⑂", 0xFF0969DA.toInt(), "拉取请求", "›", "") { push(Scr.Issues(s.full, true)) }
        navRow(nav, "▶", 0xFFE8B339.toInt(), "操作", "", "") { push(Scr.Workflows(s.full)) }
        navRow(nav, "✦", 0xFFD6409F.toInt(), "智能体", "", "") { push(Scr.Agents(s.full)) }
        navRow(nav, "🏷", 0xFF57606A.toInt(), "发行版", rels.length().toString(), "") { push(Scr.Releases(s.full)) }
        if (latest != null) {
            val lc = LinearLayout(this); lc.orientation = LinearLayout.VERTICAL
            lc.setPadding(dp(12), dp(10), dp(12), dp(10)); lc.background = Ui.rounded(this, pal.card2, 12f)
            val title = latest.s("name").ifBlank { latest.s("tag_name") }
            lc.addView(Ui.label(this, title, 14.5f, pal.text, true))
            val whenTxt = latest.s("published_at").take(10).ifBlank { "" }
            lc.addView(Ui.label(this, listOf(whenTxt, "最新").filter { it.isNotBlank() }.joinToString(" · "), 12f, pal.green, false))
            lc.setOnClickListener { push(Scr.Release(s.full, latest.s("tag_name"), title, true)) }
            nav.addView(lc, LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(54), dp(2), dp(8), dp(8)) })
        }
        navRow(nav, "👥", 0xFFE16F24.toInt(), "贡献者", contribs.length().toString(), "") { push(Scr.Contributors(s.full)) }
        navRow(nav, "👁", 0xFFF2C94C.toInt(), "关注者", repo.lg("subscribers_count").toString(), "") { push(Scr.Watchers(s.full)) }
        val licObj = repo.ob("license")
        val licTxt = licObj?.s("spdx_id").takeIf { !it.isNullOrBlank() && it != "NOASSERTION" } ?: licObj?.s("name").takeIf { !it.isNullOrBlank() } ?: "Other"
        navRow(nav, "⚖", 0xFFD64550.toInt(), "许可", licTxt, "") { push(Scr.License(s.full)) }
        col.addView(nav)
        col.addView(Ui.spacer(this, 10))
        // 当前频道（分支）
        val chan = card(12, 10)
        val chRow = Ui.hbox(this); chRow.gravity = Gravity.CENTER_VERTICAL
        chRow.addView(Ui.label(this, "⑂", 18f, pal.fgMuted(), false)); chRow.addView(Ui.hspace(this, 12))
        val chCol = Ui.vbox(this, 0, 0)
        chCol.addView(Ui.label(this, "当前频道", 12f, pal.fgMuted(), false))
        chCol.addView(Ui.label(this, "$ref ✓", 14.5f, pal.text, true))
        chRow.addView(chCol, LinearLayout.LayoutParams(0, -2, 1f))
        val changeBtn = Ui.label(this, "更改", 13.5f, pal.accent, true); changeBtn.setPadding(dp(8), dp(3), dp(8), dp(3))
        changeBtn.setOnClickListener {
            bg({ try { Api.arr(this, "/repos/${s.full}/branches?per_page=100").objs().map { it.s("name") } } catch (_: Exception) { listOf(ref) } }) { names, e ->
                if (e != null || names == null) { toast(e ?: "加载分支失败"); return@bg }
                showBranchSheet(s.full, ref, names) { s.branch = it; s.dir = ""; render() }
            }
        }
        chRow.addView(changeBtn)
        chan.addView(chRow)
        col.addView(chan)
        col.addView(Ui.spacer(this, 10))
        // 代码 / 提交
        val nav2 = card(6, 6)
        navRow(nav2, "▤", 0xFF57606A.toInt(), "代码", "", "") { push(Scr.Files(s.full, s.branch)) }
        navRow(nav2, "◉", 0xFF57606A.toInt(), "提交", "", "") { push(Scr.Commits(s.full, s.branch)) }
        col.addView(nav2)
        col.addView(Ui.spacer(this, 8))
        // 星标状态后台获取
        if (store.token().isNotBlank() && s.starred == null) {
            val g3 = gen
            Thread {
                var stt = 0
                try {
                    val h = mapOf("Accept" to "application/vnd.github+json", "Authorization" to "token ${store.token()}")
                    Net.request(store.apiBase + "/user/starred/${s.full}", "GET", h)
                    stt = 1
                } catch (e: Net.HttpError) { if (e.code != 404) stt = -1 } catch (_: Exception) { stt = -1 }
                runOnUiThread { if (g3 == gen && stt >= 0) { s.starred = stt; starBtn.text = if (stt == 1) "★ 已星标" else "☆ 星标" } }
            }.start()
        }
        // tab 内容
        val body = Ui.vbox(this, 0, 0)
        col.addView(body, LinearLayout.LayoutParams(-1, -2))
        when (s.tab) {
            "overview" -> readmeTab(body, s, ref)
            "code" -> codeTab(body, s, ref)
            "commits" -> commitsTab(body, s, ref)
            "issues" -> issuesTab(body, s)
            "pulls" -> pullsTab(body, s)
            "releases" -> releasesTab(body, s)
            "actions" -> actionsTab(body, s)
        }
        // 危险操作：删除仓库（服务端校验管理员权限，需要 delete_repo 权限）
        col.addView(Ui.spacer(this, 16))
        val danger = Ui.button(this, "删除此仓库", 12.5f, pal.red, pal.card, 16f, 14, 9, true, pal.border)
        danger.setOnClickListener {
            if (store.token().isBlank()) { showLoginDialog { render() }; return@setOnClickListener }
            android.app.AlertDialog.Builder(this).setTitle("删除仓库？")
                .setMessage("将永久删除 ${s.full} 及其全部代码、Issue、Release，操作不可恢复。\n\n需要令牌具备 delete_repo 权限。")
                .setNegativeButton("取消", null)
                .setPositiveButton("永久删除") { _, _ ->
                    val pd = android.app.ProgressDialog.show(this, "", "正在删除 ${s.full}…", true, false)
                    bg({ Api.call(this, "DELETE", "/repos/${s.full}"); true }) { _, e ->
                        try { pd.dismiss() } catch (_: Exception) {}
                        if (e != null) toast(e) else {
                            Api.clearCache(); toast("已删除 ${s.full}")
                            stack.clear(); stack.add(Scr.Root(0)); render()
                        }
                    }
                }.show()
        }
        col.addView(danger)
        col.addView(Ui.label(this, "仅仓库管理员可删除；删除前请确认已备份。", 11.5f, pal.fgMuted(), false).also { it.setPadding(dp(2), dp(6), 0, 0) })
    }
    return page
}

fun MainActivity.shareDialog(full: String, url: String) {
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, full, 15f, pal.text, true)); box.addView(Ui.spacer(this, 6))
    val u = Ui.label(this, url, 13f, pal.accent, false); u.setTextIsSelectable(true); box.addView(u)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("关闭", null).setNeutralButton("在浏览器打开", null).create()
    dlg.setOnShowListener { dlg.getButton(android.app.AlertDialog.BUTTON_NEUTRAL).setOnClickListener { dlg.dismiss(); openBrowser(this, url) } }
    dlg.show()
}

// ---------- 仓库首页概览（README + 最近提交） ----------
fun MainActivity.readmeTab(col: LinearLayout, s: Scr.Repo, ref: String) {
    col.addView(loadingView("正在加载 README…"))
    bg({
        var name = ""; var readme = ""; var sha = ""
        try { val r = Api.obj(this, "/repos/${s.full}/readme?ref=${Net.urlEnc(ref)}"); name = r.s("name"); sha = r.s("sha"); readme = U.mdToPlain(Net.b64Decode(r.s("content"))) } catch (_: Exception) {}
        val commits = try { Api.arr(this, "/repos/${s.full}/commits?sha=${Net.urlEnc(ref)}&per_page=5").objs() } catch (_: Exception) { emptyList<JSONObject>() }
        arrayOf<Any>(name, readme, sha, commits)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val nm = res[0] as String; val txt = res[1] as String; val sha = res[2] as String
        val commits = @Suppress("UNCHECKED_CAST") (res[3] as List<JSONObject>)
        if (txt.isNotBlank()) {
            val rc = card(14, 12)
            val rh = Ui.hbox(this); rh.gravity = Gravity.CENTER_VERTICAL
            rh.addView(Ui.label(this, "ⓘ README · $nm", 13f, pal.fgMuted(), true), LinearLayout.LayoutParams(0, -2, 1f))
            val eb = Ui.label(this, "编辑", 13.5f, pal.accent, true); eb.setPadding(dp(8), dp(2), dp(4), dp(2))
            eb.setOnClickListener { editReadme(s, ref, nm, sha) }
            rh.addView(eb); rc.addView(rh); rc.addView(Ui.spacer(this, 4))
            val tv = Ui.label(this, txt.take(20000), 13.5f, pal.text, false)
            tv.setLineSpacing(dp(3).toFloat(), 1.15f); tv.setTextIsSelectable(true); Ui.fills(tv); rc.addView(tv)
            col.addView(rc)
        } else {
            col.addView(Ui.label(this, "此仓库暂无 README", 13f, pal.fgMuted(), false).also { it.setPadding(dp(4), dp(8), 0, dp(8)) })
        }
        if (commits.isNotEmpty()) { col.addView(sectionTitle("最近提交")); for (c in commits) col.addView(commitRow(c) { push(Scr.Commit(s.full, c.s("sha"))) }) }
    }
}

fun MainActivity.editReadme(s: Scr.Repo, ref: String, readmeName: String, readmeSha: String) {
    if (store.token().isBlank()) { showLoginDialog { render() }; return }
    bg({ val o = Api.obj(this, "/repos/${s.full}/contents/${encPath(readmeName)}?ref=${Net.urlEnc(ref)}"); Pair(Net.b64Decode(o.s("content")), o.s("sha").ifBlank { readmeSha }) }) { pr, e ->
        if (e != null || pr == null) { toast(e ?: "读取 README 失败"); return@bg }
        val box = Ui.vbox(this, 20, 10)
        box.addView(Ui.label(this, "编辑 $readmeName · $ref", 15f, pal.text, true)); box.addView(Ui.spacer(this, 6))
        val et = field("支持 Markdown", true); et.setText(pr.first); box.addView(et)
        val msg = field("提交说明（可选）"); box.addView(Ui.spacer(this, 6)); box.addView(msg)
        val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
        dlg.setOnShowListener {
            dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                dlg.dismiss()
                val pd = android.app.ProgressDialog.show(this, "", "正在保存 $readmeName…", true, false)
                bg({
                    val b = JSONObject().put("message", msg.text.toString().ifBlank { "docs: update $readmeName via Macang" })
                        .put("content", Net.b64Encode(et.text.toString())).put("sha", pr.second).put("branch", ref)
                    Api.send(this, "PUT", "/repos/${s.full}/contents/${encPath(readmeName)}", b); true
                }) { _, err2 ->
                    try { pd.dismiss() } catch (_: Exception) {}
                    if (err2 != null) toast(err2) else { toast("已保存 $readmeName"); Api.clearCache(); render() }
                }
            }
        }
        dlg.show()
    }
}

// ---------- 独立文件浏览页（对标 GitHub 官方 App「文件」页） ----------
fun MainActivity.filesView(s: Scr.Files, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载文件…"))
    val page = scrollPage(col)
    bg({
        val repo = Api.obj(this, "/repos/${s.full}", fresh = false)
        val ref = s.branch ?: repo.s("default_branch", "main")
        val branches = try { Api.arr(this, "/repos/${s.full}/branches?per_page=100").objs().map { it.s("name") } } catch (_: Exception) { listOf(ref) }
        var contents: JSONArray = JSONArray()
        try { contents = JSONArray(Api.get(this, "/repos/${s.full}/contents/${encPath(s.dir)}?ref=${Net.urlEnc(ref)}")) } catch (e: RuntimeException) { if (s.dir.isNotBlank()) throw e }
        arrayOf<Any>(ref, branches, contents)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val ref = res[0] as String; val branches = @Suppress("UNCHECKED_CAST") (res[1] as List<String>); val contents = res[2] as JSONArray
        // 顶部分支 / 新建文件（紧凑一行）
        val bar = Ui.hbox(this); bar.gravity = Gravity.CENTER_VERTICAL
        val bsel = Ui.button(this, "⎇ $ref ▾", 12.5f, pal.text, pal.card, 9f, 10, 7, true, pal.border)
        bsel.setOnClickListener { showBranchSheet(s.full, ref, branches) { s.branch = it; s.dir = ""; render() } }
        bar.addView(bsel)
        if (s.dir.isNotBlank()) {
            bar.addView(Ui.hspace(this, 8))
            val up = Ui.button(this, "上一级", 12.5f, pal.text, pal.card, 9f, 10, 7, true, pal.border)
            up.setOnClickListener { s.dir = s.dir.substringBeforeLast('/', ""); render() }
            bar.addView(up)
        }
        bar.addView(View(this).also { it.layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
        val sh = Ui.button(this, "分享", 12.5f, pal.text, pal.card, 9f, 10, 7, true, pal.border)
        sh.setOnClickListener { shareDialog(s.full, "https://github.com/${s.full}") }
        bar.addView(sh); bar.addView(Ui.hspace(this, 8))
        val newBtn = Ui.button(this, "新建文件", 12.5f, Color.WHITE, pal.accent, 9f, 11, 6, true)
        newBtn.setOnClickListener {
            if (store.token().isBlank()) showLoginDialog { render() }
            else newFileDialog(Scr.Repo(s.full, "code", s.branch, s.dir), ref)
        }
        bar.addView(newBtn)
        col.addView(bar)
        col.addView(Ui.spacer(this, 8))
        if (s.dir.isNotBlank()) {
            val bc = Ui.hbox(this)
            val rootTv = Ui.label(this, "根目录", 13f, pal.accent, true); rootTv.setOnClickListener { s.dir = ""; render() }
            bc.addView(rootTv)
            var acc = ""
            for (part in s.dir.split("/")) {
                bc.addView(Ui.label(this, " / ", 13f, pal.fgMuted(), false))
                acc = if (acc.isEmpty()) part else "$acc/$part"
                val pth = acc
                val tv = Ui.label(this, part, 13f, pal.accent, true); tv.setOnClickListener { s.dir = pth; render() }
                bc.addView(tv)
            }
            col.addView(bc); col.addView(Ui.spacer(this, 6))
        }
        // 清爽列表：蓝色文件夹图标 + 灰色文件图标，不显示大小与多余箭头
        val items = contents.objs().sortedWith(compareByDescending<JSONObject> { it.s("type") == "dir" }.thenBy { it.s("name").lowercase() })
        val listCard = card(2, 2)
        if (items.isEmpty()) listCard.addView(Ui.label(this, "这个目录是空的", 13.5f, pal.fgMuted(), false).also { it.setPadding(dp(14), dp(14), 0, dp(14)) })
        for (it in items) {
            val isDir = it.s("type") == "dir"
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(12), dp(11), dp(12), dp(11))
            val ic = TextView(this); ic.text = if (isDir) "📁" else "📄"; ic.textSize = 19f; ic.gravity = Gravity.CENTER
            row.addView(ic, LinearLayout.LayoutParams(dp(32), -2))
            row.addView(Ui.hspace(this, 12))
            val nm = Ui.label(this, it.s("name"), 15.5f, if (isDir) pal.accent else pal.text, isDir)
            nm.maxLines = 1; nm.ellipsize = TextUtils.TruncateAt.END
            row.addView(nm, LinearLayout.LayoutParams(0, -2, 1f))
            val itemPath = it.s("path")
            row.setOnClickListener { if (isDir) { s.dir = itemPath; render() } else push(Scr.Blob(s.full, itemPath, ref)) }
            listCard.addView(row)
            if (it != items.last()) {
                val dv = View(this); dv.setBackgroundColor(pal.border)
                listCard.addView(dv, LinearLayout.LayoutParams(-1, 1).apply { setMargins(dp(58), 0, dp(10), 0) })
            }
        }
        col.addView(listCard)
    }
    return page
}

// ---------- 代码 tab ----------
fun MainActivity.codeTab(col: LinearLayout, s: Scr.Repo, ref: String) {
    col.addView(loadingView("正在加载目录与 README…"))
    bg({
        val branches = try { Api.arr(this, "/repos/${s.full}/branches?per_page=100").objs().map { it.s("name") } } catch (_: Exception) { listOf(ref) }
        var contents: JSONArray = JSONArray()
        try {
            val txt = Api.get(this, "/repos/${s.full}/contents/${encPath(s.dir)}?ref=${Net.urlEnc(ref)}")
            contents = JSONArray(txt)
        } catch (e: RuntimeException) {
            if (s.dir.isNotBlank()) throw e
        }
        var readmeName = ""; var readme = ""; var readmeSha = ""
        if (s.dir.isEmpty()) {
            try {
                val r = Api.obj(this, "/repos/${s.full}/readme?ref=${Net.urlEnc(ref)}")
                readmeName = r.s("name"); readmeSha = r.s("sha")
                readme = U.mdToPlain(Net.b64Decode(r.s("content")))
            } catch (_: Exception) {}
        }
        val commits = try { Api.arr(this, "/repos/${s.full}/commits?sha=${Net.urlEnc(ref)}&per_page=5").objs() } catch (_: Exception) { emptyList<JSONObject>() }
        arrayOf<Any>(branches, contents, readmeName, readme, commits, readmeSha)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val branches = @Suppress("UNCHECKED_CAST") (res[0] as List<String>)
        val contents = res[1] as JSONArray
        val readmeName = res[2] as String
        val readme = res[3] as String
        val commits = @Suppress("UNCHECKED_CAST") (res[4] as List<JSONObject>)
        val readmeSha = res[5] as String
        // 分支 + 新建文件 + 刷新
        val brow = Ui.hbox(this)
        val bsel = Ui.button(this, "⎇ $ref  ▾", 12.5f, pal.text, pal.card, 9f, 10, 7, true, pal.border)
        bsel.setOnClickListener {
            val names = branches.toTypedArray()
            android.app.AlertDialog.Builder(this).setTitle("切换分支 / 标签").setItems(names) { _, i -> s.branch = names[i]; s.dir = ""; render() }.show()
        }
        brow.addView(bsel); brow.addView(Ui.hspace(this, 8))
        val newBtn = Ui.button(this, "新建文件", 12.5f, Color.WHITE, pal.accent, 9f, 11, 7, true)
        newBtn.setOnClickListener { if (store.token().isBlank()) showLoginDialog { render() } else newFileDialog(s, ref) }
        brow.addView(newBtn); brow.addView(Ui.hspace(this, 8))
        val rf = Ui.button(this, "刷新", 12.5f, pal.text, pal.card, 9f, 11, 7, true, pal.border)
        rf.setOnClickListener { refreshAll() }
        brow.addView(rf)
        col.addView(brow)
        col.addView(Ui.spacer(this, 10))
        // 面包屑
        if (s.dir.isNotBlank()) {
            val bc = Ui.hbox(this)
            val rootTv = Ui.label(this, "根目录", 13f, pal.accent, true); rootTv.setOnClickListener { s.dir = ""; render() }
            bc.addView(rootTv)
            var acc = ""
            for (part in s.dir.split("/")) {
                bc.addView(Ui.label(this, " / ", 13f, pal.fgMuted(), false))
                acc = if (acc.isEmpty()) part else "$acc/$part"
                val pth = acc
                val tv = Ui.label(this, part, 13f, pal.accent, true); tv.setOnClickListener { s.dir = pth; render() }
                bc.addView(tv)
            }
            col.addView(bc); col.addView(Ui.spacer(this, 6))
        }
        col.addView(Ui.label(this, if (s.dir.isBlank()) "根目录" else s.dir, 12.5f, pal.fgMuted(), true))
        col.addView(Ui.spacer(this, 6))
        val items = contents.objs().sortedWith(compareByDescending<JSONObject> { it.s("type") == "dir" }.thenBy { it.s("name").lowercase() })
        val listCard = card(4, 4)
        if (items.isEmpty()) listCard.addView(Ui.label(this, "这个目录是空的", 13f, pal.fgMuted(), false).also { it.setPadding(dp(8), dp(8), 0, dp(8)) })
        for (it in items) {
            val isDir = it.s("type") == "dir"
            val row = Ui.hbox(this)
            row.setPadding(dp(8), dp(9), dp(8), dp(9))
            row.background = Ui.rounded(this, pal.card, 8f)
            val glyph = Ui.label(this, if (isDir) "▸" else "▤", 13f, if (isDir) pal.accent else pal.fgMuted(), false)
            glyph.layoutParams = LinearLayout.LayoutParams(dp(20), -2)
            row.addView(glyph)
            row.addView(Ui.hspace(this, 6))
            row.addView(Ui.label(this, it.s("name"), 13.8f, if (isDir) pal.accent else pal.text, isDir).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
            if (!isDir) row.addView(Ui.label(this, U.fmtBytes(it.lg("size")), 11.5f, pal.fgMuted(), false))
            val itemPath = it.s("path")
            row.setOnClickListener {
                if (isDir) { s.dir = itemPath; render() } else push(Scr.Blob(s.full, itemPath, ref))
            }
            listCard.addView(row)
        }
        col.addView(listCard)
        // README
        if (readme.isNotBlank()) {
            val rc = card(14, 12)
            val rh = Ui.hbox(this); rh.gravity = Gravity.CENTER_VERTICAL
            rh.addView(Ui.label(this, "ⓘ README · $readmeName", 13f, pal.fgMuted(), true), LinearLayout.LayoutParams(0, -2, 1f))
            val editBtn = Ui.label(this, "编辑", 13.5f, pal.accent, true); editBtn.setPadding(dp(8), dp(2), dp(4), dp(2))
            editBtn.setOnClickListener {
                if (store.token().isBlank()) { showLoginDialog { render() }; return@setOnClickListener }
                bg({ val o = Api.obj(this, "/repos/${s.full}/contents/${encPath(readmeName)}?ref=${Net.urlEnc(ref)}"); Pair(Net.b64Decode(o.s("content")), o.s("sha").ifBlank { readmeSha }) }) { pr, e ->
                    if (e != null || pr == null) { toast(e ?: "读取 README 失败"); return@bg }
                    val box = Ui.vbox(this, 20, 10)
                    box.addView(Ui.label(this, "编辑 $readmeName · $ref", 15f, pal.text, true)); box.addView(Ui.spacer(this, 6))
                    val et = field("支持 Markdown", true); et.setText(pr.first); box.addView(et)
                    val msg = field("提交说明（可选）"); box.addView(Ui.spacer(this, 6)); box.addView(msg)
                    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
                    dlg.setOnShowListener {
                        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                            dlg.dismiss()
                            val pd = android.app.ProgressDialog.show(this, "", "正在保存 $readmeName…", true, false)
                            bg({
                                val b = JSONObject().put("message", msg.text.toString().ifBlank { "docs: update $readmeName via Macang" })
                                    .put("content", Net.b64Encode(et.text.toString())).put("sha", pr.second).put("branch", ref)
                                Api.send(this, "PUT", "/repos/${s.full}/contents/${encPath(readmeName)}", b); true
                            }) { _, err2 ->
                                try { pd.dismiss() } catch (_: Exception) {}
                                if (err2 != null) toast(err2) else { toast("已保存 $readmeName"); Api.clearCache(); render() }
                            }
                        }
                    }
                    dlg.show()
                }
            }
            rh.addView(editBtn)
            rc.addView(rh)
            rc.addView(Ui.spacer(this, 4))
            val tv = Ui.label(this, readme.take(20000), 13.5f, pal.text, false)
            tv.setLineSpacing(dp(3).toFloat(), 1.15f)
            tv.setTextIsSelectable(true)
            Ui.fills(tv)
            rc.addView(tv)
            col.addView(rc)
        }
        // 最近提交
        if (commits.isNotEmpty()) {
            col.addView(sectionTitle("最近提交"))
            for (c in commits) col.addView(commitRow(c) { push(Scr.Commit(s.full, c.s("sha"))) })
        }
    }
}

fun MainActivity.newFileDialog(s: Scr.Repo, ref: String) {
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "新建文件 · ${s.full}", 15f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val path = field("文件路径，可含目录，例如 docs/notes.md"); box.addView(path); box.addView(Ui.spacer(this, 8))
    val msg = field("提交说明（可选）"); box.addView(msg); box.addView(Ui.spacer(this, 8))
    val content = field("文件内容", true); box.addView(content)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val p = path.text.toString().trim().trimStart('/')
            if (p.isBlank()) { toast("请输入文件路径"); return@setOnClickListener }
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在提交到 $ref…", true, false)
            bg({
                val b = JSONObject().put("message", msg.text.toString().ifBlank { "create $p via Macang" })
                    .put("content", Net.b64Encode(content.text.toString())).put("branch", ref)
                Api.send(this, "PUT", "/repos/${s.full}/contents/${encPath(p)}", b)
                true
            }) { _, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else { toast("已提交 $p"); Api.clearCache(); render() }
            }
        }
    }
    dlg.show()
}

fun MainActivity.commitRow(c: JSONObject, onClick: () -> Unit): View {
    val sha = c.s("sha")
    val commit = c.ob("commit")
    val msg = commit?.s("message").orEmpty().lines().firstOrNull().orEmpty()
    val author = commit?.ob("author")?.s("name") ?: c.ob("author")?.s("login").orEmpty()
    val date = commit?.ob("author")?.s("date") ?: c.s("committed_date")
    val v = Ui.hbox(this)
    v.setPadding(dp(10), dp(10), dp(12), dp(10))
    v.background = Ui.rounded(this, pal.card, 12f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) }
    v.addView(avatarView(author.ifBlank { sha }, author.take(1), 30, true))
    v.addView(Ui.hspace(this, 10))
    val col = Ui.vbox(this)
    col.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
    val t = Ui.label(this, msg, 13.5f, pal.text, true); t.maxLines = 2; t.ellipsize = TextUtils.TruncateAt.END
    col.addView(t)
    col.addView(Ui.label(this, "$author · ${U.fmtAgo(date)} · ${U.fmtDate(date)}", 11.5f, pal.fgMuted(), false))
    v.addView(col)
    v.addView(Ui.hspace(this, 6))
    v.addView(Ui.label(this, sha.take(7), 12f, pal.fgMuted(), false).also { it.typeface = Typeface.MONOSPACE })
    v.setOnClickListener { onClick() }
    return v
}

fun MainActivity.commitsTab(col: LinearLayout, s: Scr.Repo, ref: String) {
    col.addView(loadingView("正在加载提交记录…"))
    bg({ Api.arr(this, "/repos/${s.full}/commits?sha=${Net.urlEnc(ref)}&per_page=30").objs() }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (list.isEmpty()) { col.addView(emptyView("还没有提交", "这个分支暂时没有提交记录")); return@bg }
        for (c in list) col.addView(commitRow(c) { push(Scr.Commit(s.full, c.s("sha"))) })
    }
}

// ---------- 问题 / 合并 ----------
fun MainActivity.issueStateChips(s: Scr.Repo, isPull: Boolean, row: LinearLayout) {
    val cur = if (isPull) s.pullState else s.issueState
    val states = listOf("open" to "开启中", "closed" to "已关闭", "all" to "全部")
    for ((k, label) in states) {
        row.addView(chip(label, cur == k) {
            if (isPull) s.pullState = k else s.issueState = k
            render()
        })
    }
}

fun MainActivity.labelPills(row: LinearLayout, labels: JSONArray?) {
    if (labels == null) return
    for (lb in labels.objs().take(3)) {
        val nm = lb.s("name")
        if (nm.isBlank()) continue
        val c = try { Color.parseColor("#" + lb.s("color", "888888")) } catch (_: Exception) { 0xFF888888.toInt() }
        val t = pillText(nm, mix(c, pal.text, 0.35f), mix(c, pal.card, 0.78f))
        t.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(6) }
        row.addView(t)
    }
}

fun MainActivity.issuesTab(col: LinearLayout, s: Scr.Repo) {
    val top = Ui.hbox(this)
    top.addView(Ui.label(this, "问题", 13.5f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
    val nb = Ui.button(this, "新建 Issue", 12f, Color.WHITE, pal.accent, 8f, 10, 6, true)
    nb.setOnClickListener { newIssueForRepo(s.full) }
    top.addView(nb)
    col.addView(top)
    col.addView(Ui.spacer(this, 8))
    val crow = hscrollChips()
    issueStateChips(s, false, crow)
    col.addView(chipsScroll(crow))
    col.addView(Ui.spacer(this, 10))
    val body = Ui.vbox(this, 0, 0); col.addView(body)
    body.addView(loadingView("正在加载问题列表…"))
    val g2 = gen
    Thread {
        var list: List<JSONObject>? = null; var err: String? = null
        try {
            list = Api.arr(this, "/repos/${s.full}/issues?state=${s.issueState}&per_page=20&sort=updated").objs().filter { !it.has("pull_request") }
        } catch (e: Exception) { err = e.message }
        runOnUiThread {
            if (g2 != gen) return@runOnUiThread
            body.removeAllViews()
            if (err != null || list == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@runOnUiThread }
            if (list!!.isEmpty()) { body.addView(emptyView("没有符合条件的问题", "换个状态筛选，或新建一个 Issue")); return@runOnUiThread }
            for (it in list!!) body.addView(issueRow(it, false, s.full) { push(Scr.Issue(s.full, it.n("number"), false)) })
        }
    }.start()
}

fun MainActivity.newIssueForRepo(full: String) {
    if (store.token().isBlank()) { showLoginDialog { render() }; return }
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "新建 Issue · $full", 15f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val title = field("标题（必填）"); box.addView(title); box.addView(Ui.spacer(this, 8))
    val body = field("内容（支持 Markdown）", true); box.addView(body)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val t = title.text.toString().trim()
            if (t.isBlank()) { toast("请输入标题"); return@setOnClickListener }
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在提交…", true, false)
            bg({
                val o = Api.send(this, "POST", "/repos/$full/issues", JSONObject().put("title", t).put("body", body.text.toString()))
                o?.n("number") ?: 0
            }) { num, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else { toast("Issue 已创建"); Api.clearCache(); push(Scr.Issue(full, num ?: 0, false)) }
            }
        }
    }
    dlg.show()
}

fun MainActivity.issueRow(it: JSONObject, isPull: Boolean, full: String, onClick: () -> Unit): View {
    val v = Ui.vbox(this, 12, 10)
    v.background = Ui.rounded(this, pal.card, 12f, pal.border, 1f)
    v.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) }
    val trow = Ui.hbox(this)
    val state = it.s("state", "open")
    val dotColor = if (isPull) (if (state == "open") pal.green else pal.red) else (if (state == "open") pal.green else pal.red)
    val dot = Ui.label(this, "●", 11f, dotColor, false); dot.setPadding(0, 0, dp(6), 0); trow.addView(dot)
    val title = Ui.label(this, it.s("title"), 14.2f, pal.text, true); title.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); title.maxLines = 2; title.ellipsize = TextUtils.TruncateAt.END
    trow.addView(title)
    if (!isPull) labelPills(trow, it.ar("labels"))
    v.addView(trow)
    val user = it.ob("user")?.s("login").orEmpty()
    val sub = when {
        isPull -> {
            val head = it.ob("head")?.s("label") ?: it.ob("head")?.s("ref").orEmpty()
            val base = it.ob("base")?.s("label") ?: it.ob("base")?.s("ref").orEmpty()
            "#${it.n("number")} · $user · ${U.fmtAgo(it.s("updated_at"))} · $base ← $head"
        }
        else -> "#${it.n("number")} · $user · ${U.fmtAgo(it.s("updated_at"))} · 评论 ${it.n("comments")}"
    }
    val stv = Ui.label(this, sub, 11.8f, pal.fgMuted(), false); stv.maxLines = 1; stv.ellipsize = TextUtils.TruncateAt.END
    v.addView(stv)
    v.setOnClickListener { onClick() }
    return v
}

fun MainActivity.pullsTab(col: LinearLayout, s: Scr.Repo) {
    val top = Ui.hbox(this)
    top.addView(Ui.label(this, "合并请求", 13.5f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
    val nb = Ui.button(this, "新建 Pull Request", 12f, Color.WHITE, pal.accent, 8f, 10, 6, true)
    nb.setOnClickListener {
        if (store.token().isBlank()) showLoginDialog { render() } else showTextDialog("新建 Pull Request", "请先在 GitHub 网页或桌面版创建分支并推送提交，然后在这里合并。\n\n网页入口：\nhttps://github.com/${s.full}/compare")
    }
    top.addView(nb)
    col.addView(top)
    col.addView(Ui.spacer(this, 8))
    val crow = hscrollChips()
    issueStateChips(s, true, crow)
    col.addView(chipsScroll(crow))
    col.addView(Ui.spacer(this, 10))
    val body = Ui.vbox(this, 0, 0); col.addView(body)
    body.addView(loadingView("正在加载合并请求…"))
    val g2 = gen
    Thread {
        var list: List<JSONObject>? = null; var err: String? = null
        try { list = Api.arr(this, "/repos/${s.full}/pulls?state=${s.pullState}&per_page=20&sort=updated").objs() } catch (e: Exception) { err = e.message }
        runOnUiThread {
            if (g2 != gen) return@runOnUiThread
            body.removeAllViews()
            if (err != null || list == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@runOnUiThread }
            if (list!!.isEmpty()) { body.addView(emptyView("没有符合条件的合并请求", "换个状态筛选看看")); return@runOnUiThread }
            for (it in list!!) body.addView(issueRow(it, true, s.full) { push(Scr.Issue(s.full, it.n("number"), true)) })
        }
    }.start()
}

// ---------- 发布 / 流水线 ----------
fun MainActivity.releasesTab(col: LinearLayout, s: Scr.Repo) {
    col.addView(loadingView("正在加载发布版本…"))
    bg({ Api.arr(this, "/repos/${s.full}/releases?per_page=10").objs() }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (list.isEmpty()) { col.addView(emptyView("还没有发布版本", "推送标签 tag 后即可在这里看到 Release")); return@bg }
        list.forEachIndexed { idx, r ->
            val c = card(14, 12)
            val h = Ui.hbox(this)
            h.addView(Ui.label(this, r.s("name").ifBlank { r.s("tag_name") }, 16.5f, pal.text, true))
            if (idx == 0 && !r.optBoolean("draft", false)) {
                val latest = pillText("最新", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt())
                latest.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(8) }
                h.addView(latest)
            }
            if (r.optBoolean("prerelease", false)) {
                val pre = pillText("预发布", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt())
                pre.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(8) }
                h.addView(pre)
            }
            c.addView(h)
            c.addView(Ui.label(this, "${r.ob("author")?.s("login").orEmpty()} 发布于 ${U.fmtAgo(r.s("published_at").ifBlank { r.s("created_at") })} · ${r.s("tag_name")}", 12f, pal.fgMuted(), false))
            val body = U.mdToPlain(r.s("body"))
            if (body.isNotBlank()) {
                c.addView(Ui.spacer(this, 8))
                val tv = Ui.label(this, body.take(8000), 13.3f, pal.text, false)
                tv.setLineSpacing(dp(2).toFloat(), 1.15f); tv.setTextIsSelectable(true)
                Ui.fills(tv); c.addView(tv)
            }
            val assets = r.ar("assets")
            if (assets != null && assets.length() > 0) {
                c.addView(Ui.spacer(this, 8))
                c.addView(Ui.label(this, "附件（${assets.length()}）", 12.5f, pal.fgMuted(), true))
                for (a in assets.objs()) {
                    val row = Ui.hbox(this)
                    row.setPadding(0, dp(6), 0, dp(6))
                    row.addView(IconView(this, "download", pal.accent, 18f))
                    row.addView(Ui.hspace(this, 8))
                    row.addView(Ui.label(this, a.s("name"), 13f, pal.accent, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
                    row.addView(Ui.label(this, "${U.fmtBytes(a.lg("size"))} · ${U.fmtNum(a.lg("download_count"))} 次下载", 11.5f, pal.fgMuted(), false))
                    row.setOnClickListener { openBrowser(this, a.s("browser_download_url")) }
                    c.addView(row)
                }
            }
            col.addView(c)
        }
    }
}

fun MainActivity.actionsTab(col: LinearLayout, s: Scr.Repo) {
    col.addView(loadingView("正在加载流水线运行记录…"))
    bg({
        val o = try { Api.obj(this, "/repos/${s.full}/actions/runs?per_page=20") } catch (e: RuntimeException) {
            if (e.message?.contains("403") == true || e.message?.contains("404") == true) JSONObject() else throw e
        }
        o.ar("workflow_runs")?.objs() ?: emptyList()
    }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (list.isEmpty()) { col.addView(emptyView("还没有流水线记录", "仓库的 GitHub Actions 运行结果会显示在这里")); return@bg }
        for (r in list) {
            val c = card(12, 10)
            val h = Ui.hbox(this)
            val status = r.s("status"); val concl = r.s("conclusion")
            val (label, fg, bg) = when {
                status == "completed" && concl == "success" -> Triple("成功", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt())
                status == "completed" && (concl == "failure" || concl == "timed_out") -> Triple("失败", pal.red, if (pal.dark) 0xFF2D1214.toInt() else 0xFFFFEBE9.toInt())
                status == "in_progress" -> Triple("进行中", pal.accent, if (pal.dark) 0xFF121D2F.toInt() else 0xFFDDF4FF.toInt())
                status == "queued" || status == "waiting" -> Triple("排队中", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt())
                status == "completed" -> Triple("已取消", pal.fgMuted(), if (pal.dark) 0xFF21262D.toInt() else 0xFFEFF1F3.toInt())
                else -> Triple(status, pal.fgMuted(), pal.sidebar)
            }
            h.addView(pillText(label, fg, bg))
            h.addView(Ui.hspace(this, 8))
            val nm = Ui.label(this, r.s("display_title").ifBlank { r.s("name") }, 13.8f, pal.text, true)
            nm.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); nm.maxLines = 1; nm.ellipsize = TextUtils.TruncateAt.END
            h.addView(nm)
            c.addView(h)
            c.addView(Ui.spacer(this, 4))
            val sub = Ui.hbox(this)
            sub.addView(Ui.label(this, "${r.s("name")} · #${r.n("run_number")} · ${r.s("event")} · ${U.fmtAgo(r.s("updated_at").ifBlank { r.s("created_at") })}", 11.8f, pal.fgMuted(), false).also {
                it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END
            })
            val view = Ui.button(this, "查看", 12f, pal.text, pal.card, 8f, 10, 5, false, pal.border)
            view.setOnClickListener { openBrowser(this, r.s("html_url")) }
            sub.addView(view)
            c.addView(sub)
            col.addView(c)
        }
    }
}

// ================== 文件查看 / 编辑 ==================
fun MainActivity.blobView(s: Scr.Blob, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载文件…"))
    val page = scrollPage(col)
    bg({ Api.obj(this, "/repos/${s.full}/contents/${encPath(s.path)}?ref=${Net.urlEnc(s.ref)}") }) { o, err ->
        col.removeAllViews()
        if (err != null || o == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val name = o.s("name")
        val size = o.lg("size")
        val htmlUrl = o.s("html_url")
        col.addView(Ui.label(this, name, 17.5f, pal.text, true))
        col.addView(Ui.label(this, "${s.full} · ${s.path} · ${U.fmtBytes(size)} · 分支 ${s.ref}", 12f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 10))
        val brow = Ui.hbox(this)
        val open = Ui.button(this, "在浏览器打开", 12.5f, pal.accent, pal.accentSoft, 9f, 11, 7, true)
        open.setOnClickListener { openBrowser(this, htmlUrl.ifBlank { o.s("download_url") }) }
        brow.addView(open); brow.addView(Ui.hspace(this, 8))
        val edit = Ui.button(this, "编辑并提交", 12.5f, Color.WHITE, pal.accent, 12f, 10, 7, true)
        edit.setOnClickListener {
            if (store.token().isBlank()) showLoginDialog { render() } else editFileDialog(s, o)
        }
        if (!U.isImage(s.path)) brow.addView(edit, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
        val del = Ui.button(this, "删除文件", 12.5f, pal.red, pal.card, 12f, 10, 7, true, pal.border)
        del.setOnClickListener {
            if (store.token().isBlank()) showLoginDialog { render() } else deleteFileDialog(s, o)
        }
        brow.addView(del, LinearLayout.LayoutParams(0, -2, 1f))
        col.addView(brow)
        col.addView(Ui.spacer(this, 10))
        val content = o.s("content")
        if (U.isImage(s.path)) {
            val c = card(14, 16)
            c.addView(Ui.label(this, "图片文件（${U.fmtBytes(size)}）", 14f, pal.text, true))
            c.addView(Ui.spacer(this, 4))
            c.addView(Ui.label(this, "安卓原生版不内嵌图片查看器，可点击上方「在浏览器打开」查看原图。", 12.5f, pal.fgMuted(), false))
            col.addView(c)
        } else if (content.isBlank() || size > 1000000L) {
            val c = card(14, 14)
            c.addView(Ui.label(this, "文件过大或为二进制，无法在应用内预览（${U.fmtBytes(size)}）", 13.5f, pal.text, false))
            col.addView(c)
        } else {
            val text = Net.b64Decode(content)
            val c = card(12, 10)
            c.background = Ui.rounded(this, pal.sidebar, 10f, pal.border, 1f)
            val tv = Ui.label(this, text.take(80000), 12.3f, pal.text, false)
            tv.typeface = Typeface.MONOSPACE
            tv.setTextIsSelectable(true)
            tv.setLineSpacing(dp(2).toFloat(), 1.1f)
            Ui.fills(tv)
            c.addView(tv)
            col.addView(c)
        }
    }
    return page
}

fun MainActivity.editFileDialog(s: Scr.Blob, file: JSONObject) {
    val sha = file.s("sha")
    val original = Net.b64Decode(file.s("content"))
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "编辑 ${s.path}", 15f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val msg = field("提交说明（可选）"); box.addView(msg); box.addView(Ui.spacer(this, 8))
    val content = field("文件内容", true); content.setText(original); box.addView(content)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在提交到 ${s.ref}…", true, false)
            bg({
                val b = JSONObject().put("message", msg.text.toString().ifBlank { "update ${s.path} via Macang" })
                    .put("content", Net.b64Encode(content.text.toString())).put("sha", sha).put("branch", s.ref)
                Api.send(this, "PUT", "/repos/${s.full}/contents/${encPath(s.path)}", b)
                true
            }) { _, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else { toast("已提交修改"); Api.clearCache(); render() }
            }
        }
    }
    dlg.show()
}

fun MainActivity.deleteFileDialog(s: Scr.Blob, file: JSONObject) {
    val sha = file.s("sha")
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "删除 ${s.path}？", 15.5f, pal.text, true)); box.addView(Ui.spacer(this, 6))
    box.addView(Ui.label(this, "将从分支 ${s.ref} 删除该文件并生成一次提交，历史记录仍保留。", 12.5f, pal.fgMuted(), false)); box.addView(Ui.spacer(this, 10))
    val msg = field("提交说明（可选）"); box.addView(msg)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("删除", null).create()
    dlg.setOnShowListener {
        val btn = dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE)
        btn.setTextColor(pal.red)
        btn.setOnClickListener {
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在删除 ${s.path}…", true, false)
            bg({
                val b = JSONObject().put("message", msg.text.toString().ifBlank { "delete ${s.path} via Macang" })
                    .put("sha", sha).put("branch", s.ref)
                Api.call(this, "DELETE", "/repos/${s.full}/contents/${encPath(s.path)}", b.toString())
                true
            }) { _, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else {
                    toast("已删除 ${s.path}"); Api.clearCache()
                    pop()
                }
            }
        }
    }
    dlg.show()
}

// ================== 提交详情 ==================
fun MainActivity.commitView(s: Scr.Commit, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载提交详情…"))
    val page = scrollPage(col)
    bg({ Api.obj(this, "/repos/${s.full}/commits/${s.sha}") }) { o, err ->
        col.removeAllViews()
        if (err != null || o == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val commit = o.ob("commit")
        val msg = commit?.s("message").orEmpty()
        val author = commit?.ob("author")?.s("name") ?: o.ob("author")?.s("login").orEmpty()
        val date = commit?.ob("author")?.s("date").orEmpty()
        val hc = card(14, 12)
        hc.addView(Ui.label(this, msg.lines().firstOrNull().orEmpty(), 16f, pal.text, true))
        val rest = msg.lines().drop(1).joinToString("\n").trim()
        if (rest.isNotBlank()) {
            hc.addView(Ui.spacer(this, 6))
            val tv = Ui.label(this, rest, 13f, pal.fgMuted(), false); tv.setLineSpacing(0f, 1.2f); Ui.fills(tv); hc.addView(tv)
        }
        hc.addView(Ui.spacer(this, 6))
        hc.addView(Ui.label(this, "$author · ${U.fmtDate(date)} · ${s.full}", 12f, pal.fgMuted(), false))
        hc.addView(Ui.label(this, s.sha, 11.5f, pal.fgMuted(), false).also { it.typeface = Typeface.MONOSPACE })
        col.addView(hc)
        val stats = o.ob("stats")
        val files = o.ar("files")?.objs() ?: emptyList()
        if (stats != null) {
            val row = Ui.hbox(this)
            row.addView(pillText("+${stats.n("additions")} 新增", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()))
            row.addView(Ui.hspace(this, 6))
            row.addView(pillText("−${stats.n("deletions")} 删除", pal.red, if (pal.dark) 0xFF2D1214.toInt() else 0xFFFFEBE9.toInt()))
            row.addView(Ui.hspace(this, 6))
            row.addView(pillText("${files.size} 个文件", pal.fgMuted(), if (pal.dark) 0xFF21262D.toInt() else 0xFFEFF1F3.toInt()))
            col.addView(row); col.addView(Ui.spacer(this, 10))
        }
        for (f in files) {
            val fc = card(12, 10)
            val fh = Ui.hbox(this)
            val st = f.s("status")
            val (stLabel, stFg, stBg) = when (st) {
                "added" -> Triple("新增", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt())
                "removed" -> Triple("删除", pal.red, if (pal.dark) 0xFF2D1214.toInt() else 0xFFFFEBE9.toInt())
                "renamed" -> Triple("重命名", pal.warn, if (pal.dark) 0xFF221D05.toInt() else 0xFFFFF8C5.toInt())
                else -> Triple("修改", pal.accent, if (pal.dark) 0xFF121D2F.toInt() else 0xFFDDF4FF.toInt())
            }
            fh.addView(pillText(stLabel, stFg, stBg))
            fh.addView(Ui.hspace(this, 6))
            val fn = Ui.label(this, f.s("filename"), 12.5f, pal.text, true)
            fn.typeface = Typeface.MONOSPACE
            fn.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
            fh.addView(fn)
            fh.addView(Ui.hspace(this, 6))
            fh.addView(Ui.label(this, "+${f.n("additions")}", 12f, pal.green, true))
            fh.addView(Ui.hspace(this, 4))
            fh.addView(Ui.label(this, "−${f.n("deletions")}", 12f, pal.red, true))
            fc.addView(fh)
            val patch = f.s("patch")
            if (patch.isNotBlank()) {
                fc.addView(Ui.spacer(this, 6))
                val sb = SpannableStringBuilder()
                val base = if (pal.dark) pal.bg else pal.sidebar
                val addBg = if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()
                val delBg = if (pal.dark) 0xFF2D1214.toInt() else 0xFFFFEBE9.toInt()
                for (line in patch.lines().take(160)) {
                    val start = sb.length
                    sb.append(line).append("\n")
                    val end = sb.length
                    when {
                        line.startsWith("+") && !line.startsWith("+++") -> {
                            sb.setSpan(ForegroundColorSpan(pal.green), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                            sb.setSpan(BackgroundColorSpan(mix(addBg, base, 0.45f)), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        }
                        line.startsWith("-") && !line.startsWith("---") -> {
                            sb.setSpan(ForegroundColorSpan(pal.red), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                            sb.setSpan(BackgroundColorSpan(mix(delBg, base, 0.45f)), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        }
                        line.startsWith("@@") -> sb.setSpan(ForegroundColorSpan(pal.accent), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    }
                }
                val tv = TextView(this)
                tv.setText(sb, TextView.BufferType.SPANNABLE)
                tv.setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 11.5f)
                tv.typeface = Typeface.MONOSPACE
                tv.setTextColor(pal.text)
                tv.setLineSpacing(dp(1).toFloat(), 1.05f)
                tv.setHorizontallyScrolling(true)
                val hs = HorizontalScrollView(this)
                hs.addView(tv)
                fc.addView(hs)
            } else {
                fc.addView(Ui.label(this, "（无文本差异，可能是二进制文件或改动过大）", 12f, pal.fgMuted(), false))
            }
            col.addView(fc)
        }
    }
    return page
}

// ================== Issue / PR 详情 ==================
fun MainActivity.issueView(s: Scr.Issue, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView(if (s.isPull) "正在加载合并请求…" else "正在加载问题…"))
    val page = scrollPage(col)
    bg({
        val issue = Api.obj(this, "/repos/${s.full}/issues/${s.num}")
        val comments = try { Api.arr(this, "/repos/${s.full}/issues/${s.num}/comments?per_page=25").objs() } catch (_: Exception) { emptyList<JSONObject>() }
        val pr = if (s.isPull) try { Api.obj(this, "/repos/${s.full}/pulls/${s.num}") } catch (_: Exception) { null } else null
        Triple(issue, comments, pr)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val issue = res.first; val comments = res.second; val pr = res.third
        val state = issue.s("state", "open")
        val merged = pr?.optBoolean("merged", false) ?: false
        val title = issue.s("title")
        val user = issue.ob("user")?.s("login").orEmpty()
        // 头部
        val hc = card(14, 12)
        val stRow = Ui.hbox(this)
        val (stLabel, stFg, stBg) = when {
            merged -> Triple("已合并", 0xFF8250DF.toInt(), if (pal.dark) 0xFF241733.toInt() else 0xFFFBEFFF.toInt())
            state == "open" -> Triple("开启中", pal.green, if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt())
            else -> Triple("已关闭", pal.red, if (pal.dark) 0xFF2D1214.toInt() else 0xFFFFEBE9.toInt())
        }
        stRow.addView(pillText(stLabel, stFg, stBg))
        stRow.addView(Ui.hspace(this, 8))
        stRow.addView(Ui.label(this, "#${s.num} · $user · ${U.fmtAgo(issue.s("created_at"))} · 评论 ${issue.n("comments")}", 12f, pal.fgMuted(), false))
        hc.addView(stRow)
        hc.addView(Ui.spacer(this, 8))
        val tt = Ui.label(this, title, 17f, pal.text, true); tt.setLineSpacing(0f, 1.15f); Ui.fills(tt); hc.addView(tt)
        val labels = issue.ar("labels")
        if (labels != null && labels.length() > 0) {
            hc.addView(Ui.spacer(this, 8))
            val lrow = Ui.hbox(this)
            for (lb in labels.objs().take(5)) {
                val nm = lb.s("name"); if (nm.isBlank()) continue
                val c = try { Color.parseColor("#" + lb.s("color", "888888")) } catch (_: Exception) { 0xFF888888.toInt() }
                val t = pillText(nm, mix(c, pal.text, 0.3f), mix(c, pal.card, 0.78f))
                t.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(6) }
                lrow.addView(t)
            }
            hc.addView(lrow)
        }
        if (pr != null) {
            hc.addView(Ui.spacer(this, 8))
            val head = pr.ob("head")?.s("label") ?: pr.ob("head")?.s("ref").orEmpty()
            val base = pr.ob("base")?.s("label") ?: pr.ob("base")?.s("ref").orEmpty()
            hc.addView(Ui.label(this, "$base ← $head · +${pr.n("additions")} −${pr.n("deletions")} · ${pr.n("changed_files")} 个文件 · ${pr.n("commits")} 个提交", 12.3f, pal.fgMuted(), false))
        }
        col.addView(hc)
        // 正文
        val body = U.mdToPlain(issue.s("body"))
        if (body.isNotBlank()) {
            val bc = card(14, 12)
            bc.addView(Ui.label(this, "正文", 12.5f, pal.fgMuted(), true))
            bc.addView(Ui.spacer(this, 4))
            val tv = Ui.label(this, body.take(16000), 13.5f, pal.text, false)
            tv.setLineSpacing(dp(2).toFloat(), 1.18f); tv.setTextIsSelectable(true); Ui.fills(tv)
            bc.addView(tv)
            col.addView(bc)
        }
        // 操作
        if (store.token().isNotBlank()) {
            val arow = Ui.hbox(this)
            val commentBtn = Ui.button(this, "发表评论", 12.5f, pal.accent, pal.accentSoft, 12f, 10, 7, true)
            commentBtn.setOnClickListener { commentDialog(s) }
            arow.addView(commentBtn, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
            val editIssue = Ui.button(this, "编辑", 12.5f, pal.text, pal.card, 12f, 10, 7, true, pal.border)
            editIssue.setOnClickListener { editIssueDialog(s, title, issue.s("body")) }
            arow.addView(editIssue, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
            if (!merged) {
                val toggle = Ui.button(this, if (state == "open") "关闭" else "重新开启", 12.5f, if (state == "open") pal.red else pal.green, pal.card, 9f, 11, 7, true, pal.border)
                toggle.setOnClickListener {
                    val ns = if (state == "open") "closed" else "open"
                    val path = if (s.isPull) "/repos/${s.full}/pulls/${s.num}" else "/repos/${s.full}/issues/${s.num}"
                    bg({ Api.send(this, "PATCH", path, JSONObject().put("state", ns)); true }) { _, e ->
                        if (e != null) toast(e) else { toast(if (ns == "closed") "已关闭" else "已重新开启"); Api.clearCache(); render() }
                    }
                }
                arow.addView(toggle, LinearLayout.LayoutParams(0, -2, 1f).apply { if (s.isPull && state == "open") marginEnd = dp(8) })
                if (s.isPull && state == "open") {
                    val merge = Ui.button(this, "合并", 12.5f, Color.WHITE, 0xFF8250DF.toInt(), 12f, 10, 7, true)
                    merge.setOnClickListener {
                        bg({ Api.send(this, "PUT", "/repos/${s.full}/pulls/${s.num}/merge", JSONObject().put("merge_method", "merge")); true }) { _, e ->
                            if (e != null) toast(e) else { toast("已合并 #${s.num}"); Api.clearCache(); render() }
                        }
                    }
                    arow.addView(merge, LinearLayout.LayoutParams(0, -2, 1f))
                }
            }
            col.addView(arow)
            col.addView(Ui.spacer(this, 12))
        }
        // 评论
        col.addView(sectionTitle("评论（${comments.size}）"))
        if (comments.isEmpty()) col.addView(Ui.label(this, "还没有评论", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, dp(8)) })
        for (c in comments) {
            val cc = card(12, 10)
            val ch = Ui.hbox(this)
            val cu = c.ob("user")?.s("login").orEmpty()
            ch.addView(avatarView(cu, cu.take(1), 26, true))
            ch.addView(Ui.hspace(this, 8))
            ch.addView(Ui.label(this, cu, 13.2f, pal.text, true).also { it.layoutParams = LinearLayout.LayoutParams(0, -2, 1f) })
            ch.addView(Ui.label(this, U.fmtAgo(c.s("created_at")), 11.5f, pal.fgMuted(), false))
            cc.addView(ch)
            cc.addView(Ui.spacer(this, 6))
            val ct = Ui.label(this, U.mdToPlain(c.s("body")).take(6000), 13.3f, pal.text, false)
            ct.setLineSpacing(dp(2).toFloat(), 1.15f); ct.setTextIsSelectable(true); Ui.fills(ct)
            cc.addView(ct)
            if (store.token().isNotBlank()) {
                val cid = c.s("id")
                val delRow = Ui.hbox(this); delRow.gravity = Gravity.END
                val delBtn = Ui.label(this, "删除评论", 11.8f, pal.red, true)
                delBtn.setPadding(dp(8), dp(6), dp(2), dp(2))
                delBtn.setOnClickListener {
                    android.app.AlertDialog.Builder(this).setTitle("删除这条评论？")
                        .setNegativeButton("取消", null)
                        .setPositiveButton("删除") { _, _ ->
                            bg({ Api.call(this, "DELETE", "/repos/${s.full}/issues/comments/$cid"); true }) { _, e ->
                                if (e != null) toast(e) else { toast("评论已删除"); Api.clearCache(); render() }
                            }
                        }.show()
                }
                delRow.addView(delBtn); cc.addView(delRow)
            }
            col.addView(cc)
        }
    }
    return page
}

fun MainActivity.commentDialog(s: Scr.Issue) {
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "发表评论 · #${s.num}", 15f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val body = field("评论内容（支持 Markdown）", true); box.addView(body)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("发表", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val txt = body.text.toString().trim()
            if (txt.isBlank()) { toast("请输入评论内容"); return@setOnClickListener }
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在发表评论…", true, false)
            bg({ Api.send(this, "POST", "/repos/${s.full}/issues/${s.num}/comments", JSONObject().put("body", txt)); true }) { _, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else { toast("评论已发表"); Api.clearCache(); render() }
            }
        }
    }
    dlg.show()
}

fun MainActivity.editIssueDialog(s: Scr.Issue, oldTitle: String, oldBody: String) {
    val box = Ui.vbox(this, 20, 10)
    box.addView(Ui.label(this, "编辑 #${s.num}", 15.5f, pal.text, true)); box.addView(Ui.spacer(this, 8))
    val title = field("标题（必填）"); title.setText(oldTitle); box.addView(title); box.addView(Ui.spacer(this, 8))
    val body = field("内容（支持 Markdown）", true); body.setText(oldBody); box.addView(body)
    val dlg = android.app.AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("保存", null).create()
    dlg.setOnShowListener {
        dlg.getButton(android.app.AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val t = title.text.toString().trim()
            if (t.isBlank()) { toast("标题不能为空"); return@setOnClickListener }
            dlg.dismiss()
            val pd = android.app.ProgressDialog.show(this, "", "正在保存修改…", true, false)
            bg({ Api.send(this, "PATCH", "/repos/${s.full}/issues/${s.num}", JSONObject().put("title", t).put("body", body.text.toString())); true }) { _, e ->
                try { pd.dismiss() } catch (_: Exception) {}
                if (e != null) toast(e) else { toast("已保存修改"); Api.clearCache(); render() }
            }
        }
    }
    dlg.show()
}

// ================== 用户主页 ==================
fun MainActivity.userView(s: Scr.User, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载用户主页…"))
    val page = scrollPage(col)
    bg({
        val user = Api.obj(this, "/users/${s.login}")
        val repos = try { Api.arr(this, "/users/${s.login}/repos?per_page=30&sort=updated").objs() } catch (_: Exception) { emptyList<JSONObject>() }
        Pair(user, repos)
    }) { res, err ->
        col.removeAllViews()
        if (err != null || res == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val user = res.first; val repos = res.second
        val pc = card(14, 14)
        val row = Ui.hbox(this)
        row.addView(avatarView(user.s("login"), user.s("name").ifBlank { user.s("login") }.take(1), 58, true))
        row.addView(Ui.hspace(this, 12))
        val c = Ui.vbox(this)
        c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
        c.addView(Ui.label(this, user.s("name").ifBlank { user.s("login") }, 17f, pal.text, true))
        c.addView(Ui.label(this, "@${user.s("login")}", 12.5f, pal.fgMuted(), false))
        row.addView(c)
        pc.addView(row)
        val bio = user.s("bio")
        if (bio.isNotBlank()) { pc.addView(Ui.spacer(this, 8)); pc.addView(Ui.label(this, bio, 13.3f, pal.text, false)) }
        pc.addView(Ui.spacer(this, 8))
        pc.addView(Ui.label(this, "${U.fmtNum(user.lg("followers"))} 关注者 · ${U.fmtNum(user.lg("following"))} 关注 · ${U.fmtNum(user.lg("public_repos"))} 公开仓库", 12.3f, pal.fgMuted(), false))
        pc.addView(Ui.spacer(this, 10))
        val brow = Ui.hbox(this)
        val b1 = Ui.button(this, "在浏览器打开主页", 12.5f, pal.accent, pal.accentSoft, 9f, 11, 7, true)
        b1.setOnClickListener { openBrowser(this, user.s("html_url", "https://github.com/${s.login}")) }
        brow.addView(b1)
        pc.addView(brow)
        col.addView(pc)
        col.addView(sectionTitle("公开仓库（${repos.size}）"))
        if (repos.isEmpty()) col.addView(emptyView("没有公开仓库", "该用户暂时没有公开的仓库"))
        for (r in repos) col.addView(repoRow(r) { openRepo(r.s("full_name")) })
    }
    return page
}

// ================== 搜索 ==================
fun searchTypeLabel(t: String): String = when (t) {
    "users" -> "用户"; "issues" -> "问题"; "code" -> "代码"; else -> "仓库"
}

fun MainActivity.searchView(g: Int): View {
    val page = Ui.vbox(this, 0, 0)
    page.setBackgroundColor(pal.bg)
    page.setPadding(dp(14), dp(6), dp(14), 0)
    val bar = Ui.hbox(this)
    val input = EditText(this).apply {
        hint = "输入关键词，例如 rust egui、author:mcajun87…"
        setText(searchQuery); setTextSize(14.5f); setTextColor(pal.text); setHintTextColor(pal.fgMuted())
        background = Ui.rounded(this@searchView, pal.card, 16f, pal.border, 1f)
        setPadding(dp(10), dp(9), dp(10), dp(9))
        isSingleLine = true
        imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
    }
    bar.addView(input, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(6) })
    var runSearchRef: (() -> Unit)? = null
    val typeBtn = Ui.button(this, searchTypeLabel(searchType) + " ▾", 12.5f, pal.text, pal.card, 12f, 9, 9, true, pal.border)
    typeBtn.setOnClickListener {
        val labels = arrayOf("仓库", "用户", "问题（Issue/PR）", "代码")
        val keys = arrayOf("repositories", "users", "issues", "code")
        android.app.AlertDialog.Builder(this).setTitle("搜索类型").setItems(labels) { _, i ->
            searchType = keys[i]; typeBtn.text = searchTypeLabel(searchType) + " ▾"
            if (input.text.toString().trim().isNotEmpty()) runSearchRef?.invoke()
        }.show()
    }
    bar.addView(typeBtn)
    bar.addView(Ui.hspace(this, 6))
    val go = Ui.button(this, "搜索", 13f, Color.WHITE, pal.accent, 9f, 12, 9, true)
    bar.addView(go)
    page.addView(bar)
    page.addView(Ui.spacer(this, 10))
    val results = Ui.vbox(this, 0, 28)
    val sc = ScrollView(this); sc.addView(results)
    page.addView(sc, LinearLayout.LayoutParams(-1, 0, 1f))

    fun buildResults(q: String, type: String, total: Int, arr: JSONArray, body: LinearLayout) {
        body.addView(Ui.label(this, "「$q」共找到 $total 条结果（显示前 ${arr.length()} 条）", 12.3f, pal.fgMuted(), false).also { it.setPadding(0, 0, 0, dp(8)) })
        if (arr.length() == 0) { body.addView(emptyView("没有找到结果", "换个关键词或搜索类型试试")); return }
        for (it in arr.objs()) {
            when (type) {
                "repositories" -> body.addView(repoRow(it) { openRepo(it.s("full_name")) })
                "users" -> {
                    val row = Ui.hbox(this)
                    row.setPadding(dp(12), dp(10), dp(12), dp(10))
                    row.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
                    row.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) }
                    row.addView(avatarView(it.s("login"), it.s("login").take(1), 38, true))
                    row.addView(Ui.hspace(this, 10))
                    val c = Ui.vbox(this); c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
                    c.addView(Ui.label(this, it.s("login"), 14.5f, pal.text, true))
                    c.addView(Ui.label(this, "查看主页 · 公开仓库", 12f, pal.fgMuted(), false))
                    row.addView(c)
                    row.addView(IconView(this, "next", pal.fgMuted(), 16f))
                    val lg = it.s("login")
                    row.setOnClickListener { push(Scr.User(lg)) }
                    body.addView(row)
                }
                "issues" -> {
                    val full = it.s("repository_url").substringAfter("/repos/", "")
                    val isPr = it.has("pull_request")
                    body.addView(issueRow(it, isPr, full) { push(Scr.Issue(full, it.n("number"), isPr)) })
                }
                "code" -> {
                    val repo = it.ob("repository")?.s("full_name").orEmpty()
                    val row = Ui.hbox(this)
                    row.setPadding(dp(12), dp(10), dp(12), dp(10))
                    row.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
                    row.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) }
                    row.addView(IconView(this, "code", pal.accent, 22f))
                    row.addView(Ui.hspace(this, 10))
                    val c = Ui.vbox(this); c.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
                    c.addView(Ui.label(this, it.s("name"), 14f, pal.text, true))
                    c.addView(Ui.label(this, "$repo · ${it.s("path")}", 12f, pal.fgMuted(), false).also { t -> t.maxLines = 1; t.ellipsize = TextUtils.TruncateAt.END })
                    row.addView(c)
                    row.addView(IconView(this, "next", pal.fgMuted(), 16f))
                    row.setOnClickListener { openRepo(repo) }
                    body.addView(row)
                }
            }
        }
    }

    fun runSearch() {
        val q = input.text.toString().trim()
        searchQuery = q
        results.removeAllViews()
        if (q.isBlank()) {
            results.addView(emptyView("输入关键词开始搜索", "支持仓库、用户、问题（Issue/PR）和代码；代码搜索需要登录令牌"))
            return
        }
        if (searchType == "code" && store.token().isBlank()) { loginPrompt(results, "代码搜索需要登录 GitHub 令牌"); return }
        results.addView(loadingView("正在搜索「$q」…"))
        val type = searchType
        val g2 = gen + 1000
        val genAtStart = gen
        Thread {
            var err: String? = null; var total = 0; var arr: JSONArray? = null
            try {
                val path = "/search/$type?q=${Net.urlEnc(q)}&per_page=20"
                val o = Api.obj(this, path, fresh = true)
                total = o.n("total_count")
                arr = o.ar(if (type == "repositories" || type == "users") "items" else "items") ?: JSONArray()
            } catch (e: Exception) { err = e.message }
            runOnUiThread {
                if (genAtStart != gen) return@runOnUiThread
                results.removeAllViews()
                if (err != null || arr == null) { results.addView(errorView(err ?: "搜索失败") { runSearch() }); return@runOnUiThread }
                buildResults(q, type, total, arr!!, results)
            }
        }.start()
    }
    runSearchRef = { runSearch() }
    go.setOnClickListener { runSearch() }
    input.setOnEditorActionListener { _, actionId, _ ->
        if (actionId == android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH || actionId == android.view.inputmethod.EditorInfo.IME_ACTION_DONE) { runSearch(); true } else false
    }
    if (searchQuery.isNotBlank()) runSearch() else results.addView(emptyView("输入关键词开始搜索", "支持仓库、用户、问题（Issue/PR）和代码；代码搜索需要登录令牌"))
    return page
}

// ================== 通知 ==================
fun MainActivity.notifsView(g: Int): View {
    if (store.token().isBlank()) {
        val col = Ui.vbox(this, 0, 0); loginPrompt(col, "登录后查看通知"); return scrollPage(col)
    }
    val col = Ui.vbox(this, 0, 0)
    val top = Ui.hbox(this)
    val tb = Ui.button(this, "全部标为已读", 12.5f, pal.text, pal.card, 9f, 11, 7, true, pal.border)
    tb.setOnClickListener {
        bg({ Api.call(this, "PUT", "/notifications"); true }) { _, e ->
            if (e != null) toast(e) else { toast("已全部标为已读"); Api.clearCache(); render() }
        }
    }
    top.addView(tb); top.addView(Ui.hspace(this, 8))
    val rf = Ui.button(this, "刷新", 12.5f, pal.text, pal.card, 9f, 11, 7, true, pal.border)
    rf.setOnClickListener { refreshAll() }
    top.addView(rf)
    col.addView(top); col.addView(Ui.spacer(this, 10))
    col.addView(loadingView("正在加载通知…"))
    bg({ Api.arr(this, "/notifications?per_page=25").objs() }) { list, err ->
        col.removeAllViews()
        col.addView(top)
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        col.addView(Ui.spacer(this, 10))
        if (list.isEmpty()) { col.addView(emptyView("没有未读通知", "所有通知都处理完了")); return@bg }
        for (n in list) {
            val c = card(12, 10)
            val row = Ui.hbox(this)
            val unread = n.optBoolean("unread", false)
            if (unread) row.addView(Ui.label(this, "●", 10f, pal.accent, false).also { it.setPadding(0, 0, dp(6), 0) })
            val title = Ui.label(this, n.ob("subject")?.s("title").orEmpty(), 13.8f, pal.text, true)
            title.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); title.maxLines = 2; title.ellipsize = TextUtils.TruncateAt.END
            row.addView(title)
            c.addView(row)
            val repo = n.ob("repository")?.s("full_name").orEmpty()
            val reason = when (n.s("reason")) {
                "mention" -> "提到了你"; "assign" -> "指派给你"; "review_requested" -> "请求你审查"; "comment" -> "评论"; "subscribed" -> "已订阅"; "state_change" -> "状态变化"; "ci_activity" -> "流水线"; else -> n.s("reason")
            }
            c.addView(Ui.label(this, "$repo · $reason · ${U.fmtAgo(n.s("updated_at"))}", 11.8f, pal.fgMuted(), false).also { it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
            c.setOnClickListener {
                val id = n.s("id")
                bg({ try { Api.call(this, "PATCH", "/notifications/threads/$id"); true } catch (_: Exception) { false } }) { _, _ -> }
                val url = n.ob("subject")?.s("url").orEmpty()
                val after = url.substringAfter("/repos/", "")
                val parts = after.split("/")
                if (parts.size >= 4) {
                    val full = parts[0] + "/" + parts[1]
                    when (parts[2]) {
                        "pulls" -> push(Scr.Issue(full, parts[3].toIntOrNull() ?: 0, true))
                        "issues" -> push(Scr.Issue(full, parts[3].toIntOrNull() ?: 0, false))
                        "commits" -> push(Scr.Commit(full, parts[3]))
                        else -> openRepo(full)
                    }
                } else if (repo.isNotBlank()) openRepo(repo)
            }
            col.addView(c)
        }
    }
    return scrollPage(col)
}

// ================== 代码片段 Gist ==================
fun MainActivity.gistsView(g: Int): View {
    if (store.token().isBlank()) {
        val col = Ui.vbox(this, 0, 0); loginPrompt(col, "登录后查看代码片段"); return scrollPage(col)
    }
    val col = Ui.vbox(this, 0, 0)
    col.addView(loadingView("正在加载代码片段…"))
    bg({ Api.arr(this, "/gists?per_page=25").objs() }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (list.isEmpty()) { col.addView(emptyView("还没有代码片段", "点击右上角 + 新建一个私密 Gist")); return@bg }
        for (gz in list) {
            val c = card(12, 10)
            val row = Ui.hbox(this)
            val desc = Ui.label(this, gz.s("description").ifBlank { "未命名片段" }, 14f, pal.text, true)
            desc.layoutParams = LinearLayout.LayoutParams(0, -2, 1f); desc.maxLines = 1; desc.ellipsize = TextUtils.TruncateAt.END
            row.addView(desc)
            val pub = gz.optBoolean("public", false)
            row.addView(pillText(if (pub) "公开" else "私密", if (pub) pal.green else pal.fgMuted(), if (pub) (if (pal.dark) 0xFF0F2417.toInt() else 0xFFDAFBE1.toInt()) else pal.card2))
            row.addView(Ui.hspace(this, 8))
            val delG = pillText("删除", pal.red, pal.card2)
            delG.setPadding(dp(10), dp(5), dp(10), dp(5))
            delG.setOnClickListener {
                val gid = gz.s("id")
                android.app.AlertDialog.Builder(this).setTitle("删除代码片段？")
                    .setMessage("将永久删除该 Gist，操作不可恢复。")
                    .setNegativeButton("取消", null)
                    .setPositiveButton("删除") { _, _ ->
                        bg({ Api.call(this, "DELETE", "/gists/$gid"); true }) { _, e ->
                            if (e != null) toast(e) else { toast("代码片段已删除"); Api.clearCache(); render() }
                        }
                    }.show()
            }
            row.addView(delG)
            c.addView(row)
            val files = gz.ob("files")
            val names = files?.keys()?.asSequence()?.joinToString(" · ").orEmpty()
            c.addView(Ui.label(this, "$names · 更新于 ${U.fmtAgo(gz.s("updated_at"))}", 11.8f, pal.fgMuted(), false).also { it.maxLines = 1; it.ellipsize = TextUtils.TruncateAt.END })
            c.setOnClickListener {
                val id = gz.s("id")
                val pd = android.app.ProgressDialog.show(this, "", "正在加载片段内容…", true, false)
                bg({ Api.obj(this, "/gists/$id", fresh = true) }) { o, e ->
                    try { pd.dismiss() } catch (_: Exception) {}
                    if (e != null || o == null) { toast(e ?: "加载失败"); return@bg }
                    val fs = o.ob("files")
                    val sb = StringBuilder()
                    if (fs != null) {
                        for (k in fs.keys()) {
                            val fo = fs.ob(k) ?: continue
                            sb.append("── ").append(k).append(" ──\n")
                            sb.append(U.mdToPlain(fo.s("content").take(12000))).append("\n\n")
                        }
                    }
                    showTextDialog(o.s("description").ifBlank { "代码片段" }, sb.toString().trim().ifBlank { "（空）" })
                }
            }
            col.addView(c)
        }
    }
    return scrollPage(col)
}

// ================== 仓库二级页面（对标 GitHub 官方 App） ==================
fun MainActivity.emptyStateView(icon: String, title: String, bottom: Boolean = false): View {
    val v = Ui.vbox(this, 20, if (bottom) 120 else 90)
    v.gravity = Gravity.CENTER_HORIZONTAL
    v.addView(Ui.label(this, icon, 64f, pal.fgMuted(), false))
    v.addView(Ui.spacer(this, 12))
    v.addView(Ui.label(this, title, 19f, pal.text, true))
    return v
}

fun MainActivity.showBranchSheet(full: String, current: String, branches: List<String>, defaultBranch: String = current, onPick: (String) -> Unit) {
    val dlg = android.app.Dialog(this)
    val box = Ui.vbox(this, 0, 0)
    box.background = Ui.rounded(this, pal.card, 26f)
    val inner = Ui.vbox(this, 20, 16)
    val head = Ui.hbox(this); head.gravity = Gravity.CENTER_VERTICAL
    val close = Ui.label(this, "✕", 20f, pal.text, false); close.setPadding(dp(4), dp(4), dp(14), dp(4))
    close.setOnClickListener { dlg.dismiss() }
    head.addView(close)
    head.addView(Ui.label(this, "选择分支", 19f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    val done = Ui.label(this, "完成", 14f, pal.accent, true); done.setOnClickListener { dlg.dismiss() }
    head.addView(done); inner.addView(head); inner.addView(Ui.spacer(this, 10))
    val all = branches.ifEmpty { listOf(current) }
    val search = EditText(this).apply {
        hint = "搜索分支"; textSize = 15f; setSingleLine(true); setTextColor(pal.text); setHintTextColor(pal.fgMuted())
        setBackgroundColor(Color.TRANSPARENT); setPadding(dp(4), dp(8), dp(4), dp(8))
        setCompoundDrawablesWithIntrinsicBounds(android.R.drawable.ic_menu_search, 0, 0, 0); compoundDrawablePadding = dp(8)
    }
    inner.addView(search); inner.addView(Ui.spacer(this, 8))
    val list = Ui.vbox(this, 0, 0)
    fun fill(q: String) {
        list.removeAllViews()
        for (b in all.filter { q.isBlank() || it.contains(q, true) }) {
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(4), dp(11), dp(4), dp(11))
            val pill = TextView(this).apply {
                text = b; textSize = 15f; typeface = Typeface.MONOSPACE; setTextColor(pal.accent)
                setPadding(dp(10), dp(5), dp(10), dp(5)); background = Ui.rounded(this@showBranchSheet, pal.accentSoft, 8f)
            }
            row.addView(pill)
            row.addView(View(this).also { it.layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
            if (b == defaultBranch) row.addView(pillText("默认", pal.fgMuted(), pal.card2).also { it.setPadding(dp(8), dp(3), dp(8), dp(3)) })
            row.addView(Ui.hspace(this, 10))
            val chk = Ui.label(this, if (b == current) "✓" else "", 17f, pal.accent, true)
            chk.layoutParams = LinearLayout.LayoutParams(dp(22), -2)
            chk.gravity = Gravity.CENTER
            row.addView(chk)
            row.setOnClickListener { onPick(b); dlg.dismiss() }
            list.addView(row)
        }
        if (list.childCount == 0) list.addView(Ui.label(this, "没有匹配的分支", 14f, pal.fgMuted(), false).also { it.setPadding(dp(4), dp(20), 0, dp(20)) })
    }
    fill("")
    search.addTextChangedListener(object : android.text.TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
        override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) { fill(s?.toString()?.trim().orEmpty()) }
        override fun afterTextChanged(s: android.text.Editable?) {}
    })
    val sv = ScrollView(this); sv.addView(list)
    inner.addView(sv, LinearLayout.LayoutParams(-1, dp(430)))
    box.addView(inner); dlg.setContentView(box)
    dlg.window?.let { w ->
        w.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        w.setGravity(Gravity.BOTTOM); w.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    }
    dlg.show()
}

fun MainActivity.contributorsView(s: Scr.Contributors, g: Int): View {
    val col = Ui.vbox(this, 16, 12)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载贡献者…"))
    bg({ Api.arr(this, "/repos/${s.full}/contributors?per_page=100").objs() }) { items, err ->
        col.removeAllViews()
        if (err != null || items == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (items.isEmpty()) { col.addView(emptyStateView("👥", "这里还没有内容", true)); return@bg }
        for (c in items) {
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(2), dp(10), dp(2), dp(10))
            row.addView(avatarView(c.s("login"), c.s("login").take(1), 46, false))
            row.addView(Ui.hspace(this, 14))
            row.addView(Ui.label(this, c.s("login"), 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
            row.setOnClickListener { push(Scr.User(c.s("login"))) }
            col.addView(row)
        }
    }
    return page
}

fun MainActivity.watchersView(s: Scr.Watchers, g: Int): View {
    val col = Ui.vbox(this, 16, 12)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载关注者…"))
    bg({ try { Api.arr(this, "/repos/${s.full}/subscribers?per_page=100").objs() } catch (_: Exception) { emptyList<JSONObject>() } }) { items, err ->
        col.removeAllViews()
        if (err != null || items == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (items.isEmpty()) { col.addView(emptyStateView("👁", "这里还没有内容", true)); return@bg }
        for (u in items) {
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(2), dp(10), dp(2), dp(10))
            row.addView(avatarView(u.s("login"), u.s("login").take(1), 46, false))
            row.addView(Ui.hspace(this, 14))
            row.addView(Ui.label(this, u.s("login"), 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
            row.setOnClickListener { push(Scr.User(u.s("login"))) }
            col.addView(row)
        }
    }
    return page
}

fun MainActivity.licenseView(s: Scr.License, g: Int): View {
    val col = Ui.vbox(this, 16, 12)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载许可证…"))
    bg({ Api.obj(this, "/repos/${s.full}/license") }) { lic, err ->
        col.removeAllViews()
        if (err != null || lic == null) { col.addView(errorView(err ?: "此仓库没有许可证文件") { render() }); return@bg }
        col.setBackgroundColor(pal.card)
        col.addView(Ui.label(this, lic.s("name").ifBlank { "Other" }, 16f, pal.text, false))
        col.addView(Ui.spacer(this, 12))
        val txt = try { Net.b64Decode(lic.s("content")) } catch (_: Exception) { "" }
        val tv = Ui.label(this, txt.ifBlank { "许可证正文为空" }, 14.5f, pal.text, false)
        tv.setLineSpacing(dp(3).toFloat(), 1.2f); tv.setTextIsSelectable(true); Ui.fills(tv)
        col.addView(tv)
    }
    return page
}

fun MainActivity.commitsView(s: Scr.Commits, g: Int): View {
    val col = Ui.vbox(this, 16, 10)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载提交记录…"))
    bg({
        val repo = Api.obj(this, "/repos/${s.full}", fresh = false)
        val ref = s.branch ?: repo.s("default_branch", "main")
        Api.arr(this, "/repos/${s.full}/commits?sha=${Net.urlEnc(ref)}&per_page=25").objs()
    }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        for (c in list) {
            val commit = c.ob("commit"); val msg = commit?.s("message").orEmpty().lines().firstOrNull().orEmpty()
            val author = c.ob("author")?.s("login") ?: commit?.ob("author")?.s("name").orEmpty().ifBlank { "unknown" }
            val date = commit?.ob("author")?.s("date") ?: c.s("committed_date")
            val row = Ui.hbox(this); row.gravity = Gravity.TOP; row.setPadding(dp(2), dp(12), dp(2), dp(12))
            val left = Ui.vbox(this, 0, 0)
            val mt = Ui.label(this, msg, 15.5f, pal.text, true); mt.maxLines = 2; mt.ellipsize = TextUtils.TruncateAt.END
            left.addView(mt); left.addView(Ui.spacer(this, 6))
            val au = Ui.hbox(this); au.gravity = Gravity.CENTER_VERTICAL
            au.addView(avatarView(author, author.take(1).uppercase(), 20, true)); au.addView(Ui.hspace(this, 6))
            au.addView(Ui.label(this, "$author 撰写", 12.5f, pal.fgMuted(), false))
            left.addView(au)
            row.addView(left, LinearLayout.LayoutParams(0, -2, 1f))
            val right = Ui.vbox(this, 0, 0); right.gravity = Gravity.END
            val ok = Ui.label(this, "✓", 16f, 0xFF2DA44E.toInt(), true); ok.gravity = Gravity.END
            right.addView(ok)
            right.addView(Ui.label(this, U.fmtAgo(date), 12f, pal.fgMuted(), false))
            row.addView(right)
            row.setOnClickListener { push(Scr.Commit(s.full, c.s("sha"))) }
            col.addView(row)
        }
    }
    return page
}

fun MainActivity.issuesScreen(s: Scr.Issues, g: Int): View {
    val root = Ui.vbox(this, 0, 0)
    val filters = hscrollChips()
    for (label in (if (s.isPull) listOf("打开 ⌄", "标签 ⌄", "作者 ⌄", "受理人 ⌄", "里程碑 ⌄") else listOf("打开 ⌄", "标签 ⌄", "问题类型 ⌄", "作者 ⌄", "受理人 ⌄"))) {
        val c = chip(label, false) { toast("筛选：$label（当前展示打开的条目）") }
        c.setPadding(dp(14), dp(7), dp(14), dp(7))
        filters.addView(c)
    }
    val fwrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(pal.card); setPadding(dp(8), dp(8), dp(8), dp(10)) }
    fwrap.addView(chipsScroll(filters)); root.addView(fwrap)
    val body = Ui.vbox(this, 14, 8); root.addView(body)
    body.addView(loadingView("正在加载…"))
    bg({
        val arr = Api.arr(this, "/repos/${s.full}/issues?state=open&per_page=25").objs()
        arr.filter { if (s.isPull) it.ob("pull_request") != null else it.ob("pull_request") == null }
    }) { list, err ->
        body.removeAllViews()
        if (err != null || list == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        if (list.isEmpty()) { body.addView(emptyStateView(if (s.isPull) "🔀" else "📦", if (s.isPull) "没有任何拉取请求。" else "没有任何议题。", true)); return@bg }
        for (it in list) {
            val c = card(14, 12)
            val top = Ui.hbox(this); top.gravity = Gravity.TOP
            top.addView(Ui.label(this, "#${it.lg("number")}", 13f, pal.fgMuted(), false)); top.addView(Ui.hspace(this, 8))
            val tt = Ui.label(this, it.s("title"), 15f, pal.text, true); tt.maxLines = 2
            top.addView(tt, LinearLayout.LayoutParams(0, -2, 1f)); c.addView(top)
            val user = it.ob("user")?.s("login").orEmpty(); val state = if (it.s("state") == "open") "打开" else "已关闭"
            c.addView(Ui.label(this, "$state · $user · ${U.fmtAgo(it.s("updated_at"))}", 12f, pal.fgMuted(), false).also { it.setPadding(0, dp(5), 0, 0) })
            val num = it.lg("number").toInt(); c.setOnClickListener { push(Scr.Issue(s.full, num, s.isPull)) }
            body.addView(c)
        }
    }
    return root
}

private class FlowLayout(ctx: Context) : ViewGroup(ctx) {
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val avail = (width - paddingLeft - paddingRight).coerceAtLeast(1)
        var x = 0
        var y = paddingTop
        var rowH = 0
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            if (c.visibility == View.GONE) continue
            c.measure(MeasureSpec.makeMeasureSpec(avail, MeasureSpec.AT_MOST), MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
            val lp = c.layoutParams as? ViewGroup.MarginLayoutParams
            val cw = c.measuredWidth + (lp?.leftMargin ?: 0) + (lp?.rightMargin ?: 0)
            if (x > 0 && x + cw > avail) { x = 0; y += rowH; rowH = 0 }
            x += cw
            rowH = maxOf(rowH, c.measuredHeight + (lp?.topMargin ?: 0) + (lp?.bottomMargin ?: 0))
        }
        val h = (if (rowH == 0) paddingTop + paddingBottom else y + rowH + paddingBottom)
        setMeasuredDimension(width, resolveSize(h, heightMeasureSpec))
    }
    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val avail = (width - paddingLeft - paddingRight).coerceAtLeast(1)
        var x = paddingLeft
        var y = paddingTop
        var rowH = 0
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            if (c.visibility == View.GONE) continue
            val lp = c.layoutParams as? ViewGroup.MarginLayoutParams
            val lm = lp?.leftMargin ?: 0; val rm = lp?.rightMargin ?: 0
            val tm = lp?.topMargin ?: 0; val bm = lp?.bottomMargin ?: 0
            val cw = c.measuredWidth + lm + rm
            if (x > paddingLeft && x + cw > paddingLeft + avail) { x = paddingLeft; y += rowH; rowH = 0 }
            c.layout(x + lm, y + tm, x + lm + c.measuredWidth, y + tm + c.measuredHeight)
            x += cw
            rowH = maxOf(rowH, c.measuredHeight + tm + bm)
        }
    }
}

private class WorkflowStatusIcon(ctx: Context, private val status: String, private val conclusion: String, sizeDp: Int = 24) : View(ctx) {
    init { layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp)) }
    override fun onDraw(canvas: Canvas) {
        val s = minOf(width, height).toFloat()
        val cx = width / 2f; val cy = height / 2f
        val r = s * 0.36f
        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
        val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND; strokeWidth = s * 0.11f }
        val green = 0xFF1F883D.toInt(); val red = 0xFFCF222E.toInt(); val yellow = 0xFFD29922.toInt(); val gray = 0xFF8B949E.toInt()
        val done = status == "completed"
        if (done && conclusion == "success") {
            fill.color = green; canvas.drawCircle(cx, cy, r, fill)
            stroke.color = Color.WHITE; stroke.strokeWidth = s * 0.12f
            canvas.drawLine(cx - r * 0.45f, cy + r * 0.02f, cx - r * 0.1f, cy + r * 0.38f, stroke)
            canvas.drawLine(cx - r * 0.1f, cy + r * 0.38f, cx + r * 0.5f, cy - r * 0.38f, stroke)
        } else if (done && (conclusion == "failure" || conclusion == "timed_out" || conclusion == "startup_failure")) {
            fill.color = red; canvas.drawCircle(cx, cy, r, fill)
            stroke.color = Color.WHITE; stroke.strokeWidth = s * 0.12f
            canvas.drawLine(cx - r * 0.36f, cy - r * 0.36f, cx + r * 0.36f, cy + r * 0.36f, stroke)
            canvas.drawLine(cx + r * 0.36f, cy - r * 0.36f, cx - r * 0.36f, cy + r * 0.36f, stroke)
        } else if (done && conclusion == "cancelled") {
            fill.color = gray; canvas.drawCircle(cx, cy, r, fill)
            stroke.color = Color.WHITE; stroke.strokeWidth = s * 0.12f
            canvas.drawLine(cx - r * 0.36f, cy - r * 0.36f, cx + r * 0.36f, cy + r * 0.36f, stroke)
            canvas.drawLine(cx + r * 0.36f, cy - r * 0.36f, cx - r * 0.36f, cy + r * 0.36f, stroke)
        } else if (status == "in_progress") {
            stroke.color = yellow; stroke.strokeWidth = s * 0.10f; canvas.drawCircle(cx, cy, r * 0.92f, stroke)
            fill.color = yellow; canvas.drawCircle(cx, cy, r * 0.30f, fill)
        } else if (status == "queued" || status == "waiting" || status == "pending" || status == "requested") {
            stroke.color = yellow; stroke.strokeWidth = s * 0.10f; canvas.drawCircle(cx, cy, r * 0.92f, stroke)
            canvas.drawLine(cx, cy, cx, cy - r * 0.45f, stroke)
            canvas.drawLine(cx, cy, cx + r * 0.35f, cy + r * 0.2f, stroke)
        } else {
            stroke.color = gray; stroke.strokeWidth = s * 0.10f; canvas.drawCircle(cx, cy, r * 0.86f, stroke)
            if (done) { canvas.drawLine(cx - r * 0.4f, cy, cx + r * 0.4f, cy, stroke) }
        }
    }
}

private fun formatDurationSec(sec: Long): String {
    val s = sec.coerceAtLeast(0)
    return when {
        s < 60 -> "$s 秒"
        s < 3600 -> { val m = s / 60; val r = s % 60; if (r == 0L) "$m 分钟" else "$m 分 $r 秒" }
        else -> { val h = s / 3600; val m = (s % 3600) / 60; "$h 小时 $m 分" }
    }
}

private fun durationBetween(start: String, end: String): String {
    val a = U.parseIso(start) ?: return ""
    val b = U.parseIso(end) ?: return ""
    return formatDurationSec((b.time - a.time) / 1000)
}

private fun isRunActive(status: String): Boolean = status != "completed"

fun MainActivity.wfRunStatusText(status: String, conclusion: String, listStyle: Boolean = false): String = when {
    status == "completed" -> when (conclusion) {
        "success" -> "成功"; "failure", "timed_out", "startup_failure" -> "失败"
        "cancelled" -> "已取消"; "skipped" -> "已跳过"; "action_required" -> "需要处理"
        else -> "已完成"
    }
    status == "in_progress" -> if (listStyle) "正在进行" else "进行中"
    status == "queued" -> "排队中"
    status == "waiting" -> "等待中"
    status == "requested" -> "已请求"
    else -> status.ifBlank { "未知" }
}

fun MainActivity.wfChip(text: String): TextView {
    val t = Ui.label(this, text, 12.5f, pal.text2, false)
    t.setPadding(dp(10), dp(5), dp(10), dp(6))
    t.background = Ui.rounded(this, pal.card, 100f, pal.border, 1f)
    t.layoutParams = LinearLayout.LayoutParams(-2, -2).apply { setMargins(0, 0, dp(8), dp(8)) }
    return t
}

fun MainActivity.workflowsView(s: Scr.Workflows, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载工作流…").also { it.setPadding(0, dp(24), 0, dp(24)) })
    bg({
        val obj = Api.obj(this, "/repos/${s.full}/actions/workflows", true)
        val wfs = obj.ar("workflows")?.objs().orEmpty()
        val out = ArrayList<Pair<JSONObject, Pair<Long, String>>>()
        for (w in wfs) {
            var count = 0L; var latest = ""
            try {
                val rid = w.lg("id")
                val ro = Api.obj(this, "/repos/${s.full}/actions/workflows/$rid/runs?per_page=1")
                count = ro.lg("total_count")
                latest = ro.ar("workflow_runs")?.objs()?.firstOrNull()?.s("updated_at").orEmpty()
            } catch (_: Exception) { latest = w.s("updated_at") }
            out.add(w to Pair(count, latest))
        }
        out
    }) { list, err ->
        col.removeAllViews()
        if (err != null || list == null) { col.addView(errorView(err ?: "加载工作流失败") { render() }.also { it.setPadding(dp(16), dp(16), dp(16), 0) }); return@bg }
        if (list.isEmpty()) { col.addView(emptyStateView("⚙", "暂无工作流", true)); return@bg }
        for ((w, stat) in list) {
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL
            row.setBackgroundColor(pal.card)
            row.setPadding(dp(16), dp(14), dp(16), dp(14))
            val ic = TextView(this).apply {
                text = "⑂"; textSize = 19f; setTextColor(pal.fgMuted()); gravity = Gravity.CENTER
                typeface = AppFonts.get(this@workflowsView, false)
            }
            row.addView(ic, LinearLayout.LayoutParams(dp(28), -2))
            row.addView(Ui.hspace(this, 10))
            val cc = Ui.vbox(this, 0, 0)
            cc.addView(Ui.label(this, w.s("name").ifBlank { "未命名工作流" }, 17f, pal.text, true))
            val latest = stat.second
            cc.addView(Ui.label(this, "最新: " + (if (latest.isBlank()) "暂无运行" else U.fmtAgo(latest).ifBlank { latest.take(10) }), 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
            row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(Ui.label(this, stat.first.toString(), 15f, pal.fgMuted(), false))
            row.setOnClickListener { push(Scr.Workflow(s.full, w.lg("id"), w.s("name"), w.s("path"))) }
            col.addView(row, LinearLayout.LayoutParams(-1, -2))
            val line = View(this); line.setBackgroundColor(pal.border); line.layoutParams = LinearLayout.LayoutParams(-1, 1); col.addView(line)
        }
    }
    return page
}

fun MainActivity.workflowHasDispatch(full: String, path: String, defaultBranch: String, runs: List<JSONObject>): Boolean {
    if (runs.any { it.s("event") == "workflow_dispatch" }) return true
    return try {
        val c = Api.obj(this, "/repos/$full/contents/$path?ref=$defaultBranch")
        val raw = c.s("content").replace("\n", "").replace("\r", "")
        if (raw.isBlank()) return false
        val txt = String(android.util.Base64.decode(raw, android.util.Base64.DEFAULT))
        txt.contains("workflow_dispatch")
    } catch (_: Exception) { false }
}

fun MainActivity.workflowDetailView(s: Scr.Workflow, g: Int): View {
    val col = Ui.vbox(this, 0, 0)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载工作流运行记录…").also { it.setPadding(0, dp(24), 0, dp(24)) })
    bg({
        val wf = Api.obj(this, "/repos/${s.full}/actions/workflows/${s.id}", true)
        val ro = Api.obj(this, "/repos/${s.full}/actions/workflows/${s.id}/runs?per_page=30", true)
        val runs = ro.ar("workflow_runs")?.objs().orEmpty()
        val repo = try { Api.obj(this, "/repos/${s.full}") } catch (_: Exception) { JSONObject() }
        val def = repo.s("default_branch", runs.firstOrNull()?.s("head_branch").orEmpty().ifBlank { "main" })
        val hasDispatch = workflowHasDispatch(s.full, s.path, def, runs)
        Triple(wf, runs, Pair(def, hasDispatch))
    }) { data, err ->
        col.removeAllViews()
        if (err != null || data == null) { col.addView(errorView(err ?: "加载工作流失败") { render() }.also { it.setPadding(dp(16), dp(14), dp(16), 0) }); return@bg }
        val (wf, runs, meta) = data
        val def = meta.first; val hasDispatch = meta.second
        val name = wf.s("name").ifBlank { s.name }
        if (hasDispatch) {
            val banner = Ui.vbox(this, 14, 12)
            banner.background = Ui.rounded(this, ghBlueSoft(), 12f)
            banner.addView(Ui.label(this, "此工作流具有 workflow_dispatch 事件触发器。", 14.5f, pal.text, false))
            banner.addView(Ui.spacer(this, 10))
            val runTxt = Ui.label(this, "运行工作流", 15f, ghBlue(), true)
            runTxt.gravity = Gravity.END
            runTxt.setPadding(dp(8), dp(4), dp(4), dp(4))
            runTxt.setOnClickListener {
                if (store.token().isBlank()) showLoginDialog { render() } else loadAndShowWorkflowConfig(s, def)
            }
            val wrap = Ui.hbox(this); wrap.gravity = Gravity.END
            wrap.addView(runTxt)
            banner.addView(wrap)
            val bwrap = Ui.vbox(this, 16, 10); bwrap.addView(banner)
            col.addView(bwrap)
        } else {
            col.addView(Ui.spacer(this, dp(6)))
        }
        if (runs.isEmpty()) {
            col.addView(emptyStateView("▶", "还没有运行记录", true))
        }
        for (r in runs) {
            val status = r.s("status"); val concl = r.s("conclusion")
            val row = Ui.hbox(this); row.gravity = Gravity.TOP
            row.setBackgroundColor(pal.card)
            row.setPadding(dp(16), dp(14), dp(12), dp(12))
            val icWrap = Ui.vbox(this, 0, 2); icWrap.addView(WorkflowStatusIcon(this, status, concl, 23))
            row.addView(icWrap)
            row.addView(Ui.hspace(this, 12))
            val main = Ui.vbox(this, 0, 0)
            val title = Ui.label(this, r.s("display_title").ifBlank { r.s("name").ifBlank { name } }, 15.5f, pal.text, true)
            title.maxLines = 2; title.ellipsize = TextUtils.TruncateAt.END
            main.addView(title)
            val actor = r.ob("actor")?.s("login").orEmpty().ifBlank { "未知用户" }
            val kind = if (r.s("event") == "workflow_dispatch") "手动请求" else "提交"
            val num = r.lg("run_number")
            main.addView(Ui.label(this, "${r.s("name").ifBlank { name }} #$num（通过 $actor 的$kind）", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, dp(8)) })
            val chips = FlowLayout(this)
            val stText = wfRunStatusText(status, concl, true)
            if (status != "completed") chips.addView(wfChip("◉ $stText"))
            else {
                val dur = durationBetween(r.s("run_started_at").ifBlank { r.s("created_at") }, r.s("updated_at"))
                if (dur.isNotBlank()) chips.addView(wfChip("◷ $dur"))
            }
            if (r.s("head_branch").isNotBlank()) chips.addView(wfChip("⑂ ${r.s("head_branch")}"))
            val ago = U.fmtAgo(r.s("updated_at").ifBlank { r.s("created_at") })
            if (ago.isNotBlank()) chips.addView(wfChip("▦ $ago"))
            main.addView(chips)
            row.addView(main, LinearLayout.LayoutParams(0, -2, 1f))
            val dots = Ui.label(this, "⋯", 19f, pal.fgMuted(), false)
            dots.setPadding(dp(6), 0, dp(2), dp(8))
            dots.setOnClickListener { anchor ->
                val pm = android.widget.PopupMenu(this, anchor)
                pm.menu.add("查看运行详情"); pm.menu.add("在浏览器打开")
                pm.setOnMenuItemClickListener { item ->
                    if (item.title == "查看运行详情") push(Scr.WorkflowRun(s.full, name, r.lg("id")))
                    else openBrowser(this, r.s("html_url"))
                    true
                }
                pm.show()
            }
            row.addView(dots)
            row.setOnClickListener { push(Scr.WorkflowRun(s.full, name, r.lg("id"))) }
            col.addView(row, LinearLayout.LayoutParams(-1, -2))
            val line = View(this); line.setBackgroundColor(pal.border); line.layoutParams = LinearLayout.LayoutParams(-1, 1); col.addView(line)
        }
        if (runs.any { isRunActive(it.s("status")) }) {
            android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ if (g == gen) render() }, 5000)
        }
    }
    return page
}

fun MainActivity.handleWorkflowError(err: String) {
    val lower = err.lowercase()
    val permission = err.contains("403") || lower.contains("not accessible by personal access token") ||
        (lower.contains("workflow") && lower.contains("scope")) || lower.contains("actions") && lower.contains("permission")
    if (!permission) { toast(err); return }
    android.app.AlertDialog.Builder(this)
        .setTitle("令牌缺少工作流写权限")
        .setMessage("GitHub 返回 403，当前令牌无权触发或取消工作流。\n\n经典令牌：请勾选 repo 和 workflow。\n细粒度令牌：请授权目标仓库，并在仓库权限中把 Actions 设为 Read and write。\n\n修改后请更换令牌再重试。")
        .setPositiveButton("打开令牌设置") { _, _ -> openBrowser(this, "https://github.com/settings/personal-access-tokens") }
        .setNeutralButton("更换令牌") { _, _ -> showLoginDialog { render() } }
        .setNegativeButton("关闭", null)
        .show()
}

fun MainActivity.loadAndShowWorkflowConfig(s: Scr.Workflow, fallbackBranch: String) {
    val pd = ProgressDialog.show(this, "", "正在加载分支…", true, false)
    bg({
        val repo = try { Api.obj(this, "/repos/${s.full}") } catch (_: Exception) { JSONObject() }
        val def = repo.s("default_branch", fallbackBranch).ifBlank { fallbackBranch }
        val branches = try { Api.arr(this, "/repos/${s.full}/branches?per_page=100").objs().map { it.s("name") }.filter { it.isNotBlank() } } catch (_: Exception) { listOf(def) }
        Triple(def, branches, true)
    }) { data, err ->
        try { pd.dismiss() } catch (_: Exception) {}
        if (err != null || data == null) { toast(err ?: "加载分支失败"); return@bg }
        showWorkflowConfigSheet(s, data.first, data.second.ifEmpty { listOf(data.first) })
    }
}

fun MainActivity.showWorkflowConfigSheet(s: Scr.Workflow, defaultBranch: String, branches: List<String>) {
    val dlg = android.app.Dialog(this)
    val box = Ui.vbox(this, 0, 0)
    box.background = Ui.rounded(this, pal.card, 26f)
    val handleWrap = Ui.hbox(this); handleWrap.gravity = Gravity.CENTER_HORIZONTAL or Gravity.TOP
    handleWrap.setPadding(0, dp(10), 0, dp(2))
    val handle = View(this); handle.setBackgroundColor(pal.border)
    handle.background = Ui.rounded(this, pal.border, 3f)
    handleWrap.addView(handle, LinearLayout.LayoutParams(dp(40), dp(5)))
    box.addView(handleWrap, LinearLayout.LayoutParams(-1, -2))
    val inner = Ui.vbox(this, 20, 10)
    val head = Ui.hbox(this); head.gravity = Gravity.TOP
    val close = Ui.label(this, "✕", 22f, pal.text, false)
    close.setPadding(dp(4), dp(4), dp(14), dp(4))
    close.setOnClickListener { dlg.dismiss() }
    head.addView(close)
    val titles = Ui.vbox(this, 0, 0)
    titles.addView(Ui.label(this, s.name, 14f, pal.fgMuted(), false))
    titles.addView(Ui.label(this, "配置工作流", 21f, pal.text, true).also { it.setPadding(0, dp(2), 0, 0) })
    head.addView(titles, LinearLayout.LayoutParams(0, -2, 1f))
    inner.addView(head)
    inner.addView(Ui.spacer(this, 18))
    var selected = if (defaultBranch.isBlank()) (branches.firstOrNull() ?: "main") else defaultBranch
    val branchRow = Ui.hbox(this); branchRow.gravity = Gravity.CENTER_VERTICAL
    branchRow.setPadding(dp(2), dp(12), dp(2), dp(12))
    branchRow.addView(Ui.label(this, "⑂", 19f, pal.fgMuted(), true))
    branchRow.addView(Ui.hspace(this, 10))
    val branchText = Ui.label(this, selected, 17f, pal.text, false)
    branchText.typeface = Typeface.MONOSPACE
    branchRow.addView(branchText, LinearLayout.LayoutParams(0, -2, 1f))
    val change = Ui.label(this, "更改", 15f, ghBlue(), true)
    change.setPadding(dp(10), dp(4), dp(4), dp(4))
    change.setOnClickListener {
        showBranchSheet(s.full, selected, branches, defaultBranch) { picked ->
            selected = picked
            branchText.text = picked
        }
    }
    branchRow.addView(change)
    inner.addView(branchRow)
    inner.addView(Ui.spacer(this, 10))
    val runBtn = Ui.button(this, "▶  运行工作流", 16f, ghBlue(), ghBlueSoft(), 12f, 18, 14, true, if (pal.dark) 0x9958A6FF.toInt() else 0x990969DA.toInt())
    runBtn.layoutParams = LinearLayout.LayoutParams(-1, -2)
    runBtn.setOnClickListener {
        if (store.token().isBlank()) { dlg.dismiss(); showLoginDialog { render() }; return@setOnClickListener }
        if (selected.isBlank()) { toast("请选择分支"); return@setOnClickListener }
        dlg.dismiss()
        val pd = ProgressDialog.show(this, "", "正在请求运行工作流…", true, false)
        val ref = selected
        val gNow = gen
        Thread {
            var err: String? = null
            try {
                Api.send(this, "POST", "/repos/${s.full}/actions/workflows/${s.id}/dispatches", JSONObject().put("ref", ref))
            } catch (e: Exception) { err = e.message ?: "请求失败" }
            runOnUiThread {
                try { pd.dismiss() } catch (_: Exception) {}
                if (err != null) { handleWorkflowError(err!!) } else {
                    Api.clearCache()
                    toast("已成功请求工作流运行。")
                    if (gNow == gen) render()
                }
            }
        }.start()
    }
    inner.addView(runBtn)
    box.addView(inner)
    dlg.setContentView(box)
    dlg.window?.let { w ->
        w.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        w.setGravity(Gravity.BOTTOM); w.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    }
    dlg.show()
}

fun MainActivity.workflowRunView(s: Scr.WorkflowRun, g: Int): View {
    val col = Ui.vbox(this, 16, 10)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载运行详情…"))
    bg({
        val run = Api.obj(this, "/repos/${s.full}/actions/runs/${s.runId}", true)
        val jobs = Api.obj(this, "/repos/${s.full}/actions/runs/${s.runId}/jobs?per_page=30", true).ar("jobs")?.objs().orEmpty()
        Pair(run, jobs)
    }) { data, err ->
        col.removeAllViews()
        if (err != null || data == null) { col.addView(errorView(err ?: "加载运行详情失败") { render() }); return@bg }
        val run = data.first; val jobs = data.second
        val status = run.s("status"); val concl = run.s("conclusion")
        val uid = s.full.substringBefore('/'); val repoName = s.full.substringAfter('/')
        val wfName = run.s("name").ifBlank { s.workflowName }
        col.addView(Ui.label(this, "▣  $uid / $repoName / $wfName", 13f, pal.fgMuted(), false))
        col.addView(Ui.label(this, wfName, 25f, pal.text, true).also { it.setPadding(0, dp(8), 0, 0) })
        col.addView(Ui.label(this, "$wfName #${run.lg("run_number")}", 16f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, dp(12)) })
        val card = Ui.vbox(this, 16, 14)
        card.background = Ui.rounded(this, pal.card, 16f, pal.border, 1f)
        val actor = run.ob("actor")?.s("login").orEmpty().ifBlank { "未知用户" }
        val event = run.s("event")
        val kind = if (event == "workflow_dispatch") "手动请求" else "提交"
        val ago = U.fmtAgo(run.s("created_at").ifBlank { run.s("run_started_at") })
        card.addView(Ui.label(this, "通过 $actor 在 $ago 的$kind 触发", 14.5f, pal.text2, false))
        card.addView(Ui.spacer(this, 8))
        val shaRow = Ui.hbox(this); shaRow.gravity = Gravity.CENTER_VERTICAL
        val sha = run.s("head_sha").take(7)
        shaRow.addView(Ui.label(this, "● $sha", 14f, pal.text, true).also { it.typeface = Typeface.MONOSPACE })
        shaRow.addView(Ui.hspace(this, 10))
        val branch = run.s("head_branch").orEmpty()
        if (branch.isNotBlank()) {
            val bchip = Ui.label(this, "⑂  $branch", 12.5f, pal.fgMuted(), false)
            bchip.setPadding(dp(10), dp(4), dp(10), dp(4))
            bchip.background = Ui.rounded(this, pal.card, 100f, pal.border, 1f)
            shaRow.addView(bchip)
        }
        card.addView(shaRow)
        card.addView(Ui.spacer(this, 12))
        card.addView(Ui.divider(this, pal))
        val stats = Ui.hbox(this); stats.gravity = Gravity.TOP
        stats.setPadding(0, dp(10), 0, 0)
        val start = run.s("run_started_at").ifBlank { run.s("created_at") }
        val dur = if (status == "completed") durationBetween(start, run.s("updated_at").ifBlank { run.s("completed_at") })
        else { val a = U.parseIso(start); if (a != null) formatDurationSec((System.currentTimeMillis() - a.time) / 1000) else "0 秒" }
        fun statCell(label: String, value: String) {
            val v = Ui.vbox(this, 0, 0)
            v.addView(Ui.label(this, label, 12.5f, pal.fgMuted(), false))
            v.addView(Ui.label(this, value, 14.5f, pal.text, true).also { it.setPadding(0, dp(3), 0, 0) })
            stats.addView(v, LinearLayout.LayoutParams(0, -2, 1f))
        }
        statCell("状态", wfRunStatusText(status, concl))
        statCell("持续时间", dur.ifBlank { "-" })
        statCell("可计费时间", "-")
        statCell("项目", repoName)
        card.addView(stats)
        col.addView(card)
        col.addView(Ui.spacer(this, 10))
        val runningJobs = jobs.count { it.s("status") != "completed" }
        col.addView(Ui.label(this, "作业", 17f, pal.text, true))
        col.addView(Ui.label(this, if (runningJobs > 0) "$runningJobs 个运行中" else "${jobs.size} 个作业", 13.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(3), 0, dp(8)) })
        val jobsCard = Ui.vbox(this, 0, 0)
        jobsCard.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
        if (jobs.isEmpty()) jobsCard.addView(Ui.label(this, "暂无作业信息", 14f, pal.fgMuted(), false).also { it.setPadding(dp(16), dp(16), dp(16), dp(16)) })
        for ((i, j) in jobs.withIndex()) {
            val jr = Ui.hbox(this); jr.gravity = Gravity.CENTER_VERTICAL
            jr.setPadding(dp(16), dp(13), dp(16), dp(13))
            val jw = Ui.vbox(this, 0, 1); jw.addView(WorkflowStatusIcon(this, j.s("status"), j.s("conclusion"), 21))
            jr.addView(jw); jr.addView(Ui.hspace(this, 12))
            val jc = Ui.vbox(this, 0, 0)
            jc.addView(Ui.label(this, j.s("name").ifBlank { "作业" }, 16f, pal.text, true))
            jc.addView(Ui.label(this, wfRunStatusText(j.s("status"), j.s("conclusion")), 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(3), 0, 0) })
            jr.addView(jc, LinearLayout.LayoutParams(0, -2, 1f))
            jr.setOnClickListener { push(Scr.WorkflowJob(s.full, wfName, s.runId, j.lg("id"), j.s("name").ifBlank { "作业" })) }
            jobsCard.addView(jr, LinearLayout.LayoutParams(-1, -2))
            if (i < jobs.size - 1) { val line = View(this); line.setBackgroundColor(pal.border); line.layoutParams = LinearLayout.LayoutParams(-1, 1).apply { setMargins(dp(16), 0, dp(16), 0) }; jobsCard.addView(line) }
        }
        col.addView(jobsCard)
        if (isRunActive(status)) {
            col.addView(Ui.spacer(this, 22))
            val cancelWrap = Ui.hbox(this); cancelWrap.gravity = Gravity.END
            val cancel = Ui.button(this, "✕  取消工作流", 15f, Color.WHITE, 0xFFCF222E.toInt(), 10f, 18, 12, true)
            cancel.setOnClickListener {
                cancel.alpha = 0.5f; cancel.isEnabled = false
                bg({
                    Api.send(this, "POST", "/repos/${s.full}/actions/runs/${s.runId}/cancel")
                    true
                }) { _, e ->
                    if (e != null) { cancel.alpha = 1f; cancel.isEnabled = true; handleWorkflowError(e) }
                    else { toast("已请求取消工作流"); Api.clearCache(); render() }
                }
            }
            cancelWrap.addView(cancel)
            col.addView(cancelWrap, LinearLayout.LayoutParams(-1, -2))
            android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ if (g == gen) render() }, 4000)
        } else {
            col.addView(Ui.spacer(this, 20))
        }
    }
    return page
}

fun MainActivity.workflowJobView(s: Scr.WorkflowJob, g: Int): View {
    val col = Ui.vbox(this, 16, 10)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载作业步骤…"))
    bg({
        Api.obj(this, "/repos/${s.full}/actions/jobs/${s.jobId}", true)
    }) { job, err ->
        col.removeAllViews()
        if (err != null || job == null) { col.addView(errorView(err ?: "加载作业失败") { render() }); return@bg }
        val status = job.s("status"); val concl = job.s("conclusion")
        val head = Ui.hbox(this); head.gravity = Gravity.CENTER_VERTICAL
        head.addView(WorkflowStatusIcon(this, status, concl, 22))
        head.addView(Ui.hspace(this, 10))
        head.addView(Ui.label(this, wfRunStatusText(status, concl), 15f, pal.text2, true))
        col.addView(head)
        col.addView(Ui.spacer(this, 8))
        val steps = job.ar("steps")?.objs().orEmpty()
        val card = Ui.vbox(this, 0, 0)
        card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
        if (steps.isEmpty()) card.addView(Ui.label(this, "该作业还没有步骤信息", 14f, pal.fgMuted(), false).also { it.setPadding(dp(16), dp(16), dp(16), dp(16)) })
        for ((i, st) in steps.withIndex()) {
            val stt = st.s("status"); val sc = st.s("conclusion")
            val row = Ui.hbox(this); row.gravity = Gravity.TOP
            row.setPadding(dp(16), dp(13), dp(16), dp(13))
            val iw = Ui.vbox(this, 0, 1); iw.addView(WorkflowStatusIcon(this, stt, sc, 21))
            row.addView(iw); row.addView(Ui.hspace(this, 12))
            val cc = Ui.vbox(this, 0, 0)
            val nm = Ui.label(this, st.s("name").ifBlank { "步骤 ${st.n("number")}" }, 15.5f, if (stt == "completed" || stt == "in_progress") pal.text else pal.fgMuted(), false)
            nm.typeface = Typeface.MONOSPACE
            nm.maxLines = 2
            cc.addView(nm)
            val sub = when {
                stt == "completed" -> durationBetween(st.s("started_at"), st.s("completed_at")).ifBlank { "完成" }
                stt == "in_progress" -> {
                    val a = U.parseIso(st.s("started_at"))
                    if (a != null) "${((System.currentTimeMillis() - a.time) / 1000).coerceAtLeast(0)} 秒前启动" else "进行中"
                }
                stt == "queued" || stt == "waiting" || stt == "pending" -> "未知"
                else -> "未知"
            }
            cc.addView(Ui.label(this, sub, 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
            row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
            if (st.s("html_url").isNotBlank()) row.setOnClickListener { openBrowser(this, st.s("html_url")) }
            card.addView(row, LinearLayout.LayoutParams(-1, -2))
            if (i < steps.size - 1) { val line = View(this); line.setBackgroundColor(pal.border); line.layoutParams = LinearLayout.LayoutParams(-1, 1); card.addView(line) }
        }
        col.addView(card)
        if (isRunActive(status)) {
            col.addView(Ui.spacer(this, 22))
            val cancelWrap = Ui.hbox(this); cancelWrap.gravity = Gravity.END
            val cancel = Ui.button(this, "✕  取消工作流", 15f, Color.WHITE, 0xFFCF222E.toInt(), 10f, 18, 12, true)
            cancel.setOnClickListener {
                cancel.alpha = 0.5f; cancel.isEnabled = false
                bg({
                    Api.send(this, "POST", "/repos/${s.full}/actions/runs/${s.runId}/cancel")
                    true
                }) { _, e ->
                    if (e != null) { cancel.alpha = 1f; cancel.isEnabled = true; handleWorkflowError(e) }
                    else { toast("已请求取消工作流"); Api.clearCache(); render() }
                }
            }
            cancelWrap.addView(cancel)
            col.addView(cancelWrap, LinearLayout.LayoutParams(-1, -2))
            android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ if (g == gen) render() }, 4000)
        } else {
            col.addView(Ui.spacer(this, 20))
        }
    }
    return page
}

fun MainActivity.loadAgentSessions(): MutableList<JSONObject> {
    val out = mutableListOf<JSONObject>()
    runCatching { val a = JSONArray(getSharedPreferences("macang_agents", Context.MODE_PRIVATE).getString("sessions", "[]")); for (i in 0 until a.length()) out.add(a.getJSONObject(i)) }
    return out
}
fun MainActivity.deleteAgentSession(time: Long) {
    val list = loadAgentSessions().filter { it.lg("time") != time }
    val a = JSONArray(); for (o in list) a.put(o)
    getSharedPreferences("macang_agents", Context.MODE_PRIVATE).edit().putString("sessions", a.toString()).apply()
}
fun MainActivity.saveAgentSession(title: String, full: String, branch: String): Long {
    val list = loadAgentSessions()
    val a = JSONArray(); for (o in list) a.put(o)
    var t = System.currentTimeMillis(); if (list.any { it.lg("time") == t }) t += 1
    val msgs = JSONArray().put(JSONObject().put("role", "user").put("text", title))
    msgs.put(JSONObject().put("role", "assistant").put("text", "已记录你的请求：「$title」。当前为本地会话记录模式，尚未接入 Copilot 远程推理。"))
    a.put(JSONObject().put("title", title).put("repo", full).put("branch", branch).put("time", t).put("messages", msgs))
    getSharedPreferences("macang_agents", Context.MODE_PRIVATE).edit().putString("sessions", a.toString()).apply()
    return t
}
fun MainActivity.loadAgentSession(time: Long): JSONObject? = loadAgentSessions().firstOrNull { it.lg("time") == time }
fun MainActivity.appendAgentMessage(time: Long, role: String, text: String) {
    val list = loadAgentSessions(); val a = JSONArray()
    for (o in list) {
        if (o.lg("time") == time) {
            val msgs = o.optJSONArray("messages") ?: JSONArray()
            msgs.put(JSONObject().put("role", role).put("text", text))
            o.put("messages", msgs)
            if (o.s("title").isBlank()) o.put("title", text.take(24))
        }
        a.put(o)
    }
    getSharedPreferences("macang_agents", Context.MODE_PRIVATE).edit().putString("sessions", a.toString()).apply()
}

fun MainActivity.agentsView(s: Scr.Agents, g: Int): View {
    val col = Ui.vbox(this, 16, 8)
    val head = Ui.hbox(this); head.gravity = Gravity.CENTER_VERTICAL
    head.addView(Ui.label(this, s.full, 13f, pal.fgMuted(), false), LinearLayout.LayoutParams(0, -2, 1f))
    head.addView(Ui.label(this, "⋮", 22f, pal.accent, true).apply { setPadding(dp(10), dp(2), dp(4), dp(6)); setOnClickListener { v ->
        val pm = android.widget.PopupMenu(this@agentsView, v)
        pm.menu.add("刷新"); pm.menu.add("查看已存档的会话")
        pm.setOnMenuItemClickListener { item -> if (item.title == "刷新") render() else { toast("暂无已存档的会话"); true }; true }
        pm.show()
    } })
    col.addView(head)
    val filters = hscrollChips()
    for (label in listOf("所有 ⌄", "类型 ⌄", "智能体 ⌄", "排序方式:近期更新")) filters.addView(chip(label, false) { toast("筛选：$label") })
    col.addView(chipsScroll(filters)); col.addView(Ui.spacer(this, 8))
    val list = loadAgentSessions().sortedByDescending { it.lg("time") }
    if (list.isEmpty()) col.addView(emptyStateView("💬", "还没有会话，点击右下角 + 新建", true))
    else for (it in list) {
        val c = card(14, 12)
        c.addView(Ui.label(this, it.s("title"), 15f, pal.text, true))
        c.addView(Ui.label(this, it.s("repo") + " · " + it.s("branch") + " · " + U.fmtAgo(java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", java.util.Locale.US).format(java.util.Date(it.lg("time")))), 12f, pal.fgMuted(), false).also { t -> t.setPadding(0, dp(4), 0, 0) })
        col.addView(c)
    }
    val sv = ScrollView(this); sv.addView(col)
    val holder = FrameLayout(this); holder.setBackgroundColor(pal.bg); holder.addView(sv, FrameLayout.LayoutParams(-1, -1))
    val fab = TextView(this).apply {
        text = "+"; textSize = 28f; setTextColor(Color.WHITE); gravity = Gravity.CENTER
        background = Ui.rounded(this@agentsView, pal.accent, 18f)
        elevation = dp(4).toFloat()
        setOnClickListener { push(Scr.NewChat(s.full)) }
    }
    holder.addView(fab, FrameLayout.LayoutParams(dp(58), dp(58)).apply { gravity = Gravity.END or Gravity.BOTTOM; setMargins(dp(16), 0, dp(16), dp(20)) })
    return holder
}

fun MainActivity.newChatView(s: Scr.NewChat, g: Int): View {
    val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(pal.card) }
    root.addView(View(this).also { it.layoutParams = LinearLayout.LayoutParams(1, 0, 1f) })
    val wrap = Ui.vbox(this, 12, 12)
    val repoRow = Ui.hbox(this); repoRow.gravity = Gravity.CENTER_VERTICAL
    val repoPill = pillText("💻 ${s.full} ⌄", pal.text, pal.card2); repoPill.setPadding(dp(12), dp(8), dp(12), dp(8))
    repoRow.addView(repoPill); repoRow.addView(Ui.hspace(this, 8))
    val cloudPill = pillText("☁ 云 ⌄", pal.text, pal.card2); cloudPill.setPadding(dp(12), dp(8), dp(12), dp(8))
    repoRow.addView(cloudPill); wrap.addView(repoRow); wrap.addView(Ui.spacer(this, 6))
    val composer = card(14, 12)
    val input = EditText(this).apply {
        hint = "询问任何信息"; textSize = 15.5f; setTextColor(pal.text); setHintTextColor(pal.fgMuted())
        setBackgroundColor(Color.TRANSPARENT); minHeight = dp(54); setPadding(dp(2), dp(4), dp(2), dp(4))
    }
    composer.addView(input, LinearLayout.LayoutParams(-1, -2))
    val ctr = Ui.hbox(this); ctr.gravity = Gravity.CENTER_VERTICAL
    ctr.addView(pillText("＋", pal.text, pal.card2))
    ctr.addView(Ui.hspace(this, 6))
    ctr.addView(pillText("⑂ ${s.branch ?: "main"} ⌄", pal.text, pal.card2))
    ctr.addView(Ui.hspace(this, 6))
    ctr.addView(pillText("💬 交互式 ⌄", pal.text, pal.card2))
    ctr.addView(View(this).also { it.layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
    val send = TextView(this).apply { text = "↑"; textSize = 20f; setTextColor(Color.WHITE); gravity = Gravity.CENTER; background = Ui.rounded(this@newChatView, pal.accent, 22f) }
    send.setOnClickListener {
        val v = input.text.toString().trim()
        if (v.isEmpty()) { toast("请输入内容"); return@setOnClickListener }
        saveAgentSession(v.take(24), s.full, s.branch ?: "main")
        stack.removeAt(stack.size - 1); if (stack.lastOrNull() !is Scr.Agents) stack.add(Scr.Agents(s.full))
        toast("已创建本地会话记录（云端推理尚未接入）"); render()
    }
    ctr.addView(send, LinearLayout.LayoutParams(dp(44), dp(44)))
    composer.addView(ctr)
    wrap.addView(composer)
    root.addView(wrap)
    return root
}

// ================== 发行版 ==================
private fun setupReleaseDate(s: String): String {
    val d = U.parseIso(s) ?: return s.take(10)
    return SimpleDateFormat("M月d日", Locale.CHINA).format(d)
}

fun MainActivity.shareText(text: String) {
    try {
        val i = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
        }
        startActivity(Intent.createChooser(i, "分享"))
    } catch (_: Exception) { toast("无法打开分享面板") }
}

fun MainActivity.releaseLatestPill(): TextView {
    val soft = if (pal.dark) 0xFF12301C.toInt() else 0xFFDAFBE1.toInt()
    val border = if (pal.dark) 0xFF2D6A3E.toInt() else 0xFF9BE2AC.toInt()
    val t = Ui.label(this, "最新发行版", 13f, pal.green, true)
    t.setPadding(dp(10), dp(5), dp(10), dp(5))
    t.background = Ui.rounded(this, soft, 7f, border, 1f)
    return t
}

fun MainActivity.releasePrePill(): TextView {
    val soft = if (pal.dark) 0xFF33260D.toInt() else 0xFFFFF8C5.toInt()
    val border = if (pal.dark) 0xFF7A5A1E.toInt() else 0xFFF0D58C.toInt()
    val t = Ui.label(this, "预发行", 12.5f, pal.warn, true)
    t.setPadding(dp(9), dp(4), dp(9), dp(4))
    t.background = Ui.rounded(this, soft, 7f, border, 1f)
    return t
}

fun MainActivity.releaseAuthorRow(rel: JSONObject, date: String): View {
    val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL
    val login = rel.ob("author")?.s("login").orEmpty().ifBlank { "未知用户" }
    row.addView(avatarView(login, null, 26, true))
    row.addView(Ui.hspace(this, 10))
    val tv = Ui.label(this, "$login 发布了此 $date", 14f, pal.text2, false)
    tv.typeface = AppFonts.get(this, false)
    row.addView(tv)
    return row
}

fun MainActivity.releasesListView(s: Scr.Releases, g: Int): View {
    val col = Ui.vbox(this, 20, 10)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载发行版…"))
    bg({
        val all = Api.arr(this, "/repos/${s.full}/releases?per_page=25", true).objs().filter { !it.optBoolean("draft", false) }
        val latest = try { Api.obj(this, "/repos/${s.full}/releases/latest", true) } catch (_: Exception) { JSONObject() }
        val latestObj = if (!latest.isNull("id")) latest else all.firstOrNull { !it.optBoolean("prerelease", false) } ?: all.firstOrNull()
        Pair(all, latestObj)
    }) { data, err ->
        col.removeAllViews()
        if (err != null || data == null) { col.addView(errorView(err ?: "加载发行版失败") { render() }); return@bg }
        val all = data.first; var latestObj = data.second
        if (all.isEmpty()) { col.addView(emptyView("还没有发行版", "推送标签 tag 后即可在这里看到 Release")); return@bg }
        if (latestObj == null) latestObj = all.firstOrNull()
        val latestId = latestObj?.lg("id") ?: -1L
        if (latestObj != null) {
            val r = latestObj
            val title = r.s("name").ifBlank { r.s("tag_name") }
            val tt = Ui.label(this, title, 24f, pal.text, true)
            tt.setLineSpacing(0f, 1.12f); Ui.fills(tt); col.addView(tt)
            col.addView(Ui.spacer(this, 10))
            col.addView(releaseLatestPill())
            col.addView(Ui.spacer(this, 12))
            col.addView(releaseAuthorRow(r, setupReleaseDate(r.s("published_at").ifBlank { r.s("created_at") })))
            val body = U.mdToPlain(r.s("body"))
            if (body.isNotBlank()) {
                col.addView(Ui.spacer(this, 14))
                val bv = Ui.label(this, body.take(2000), 15.5f, pal.text, false)
                bv.setLineSpacing(dp(3).toFloat(), 1.16f); Ui.fills(bv); col.addView(bv)
            }
            col.addView(Ui.spacer(this, 16))
            val viewBtn = Ui.label(this, "查看发布详情", 15f, ghBlue(), true)
            viewBtn.gravity = Gravity.CENTER
            viewBtn.setPadding(dp(12), dp(10), dp(12), dp(10))
            viewBtn.layoutParams = LinearLayout.LayoutParams(-1, -2)
            viewBtn.setOnClickListener { push(Scr.Release(s.full, r.s("tag_name"), title, true)) }
            col.addView(viewBtn)
            col.addView(Ui.spacer(this, 12))
            col.addView(Ui.divider(this, pal))
            col.addView(Ui.spacer(this, 14))
        }
        val others = all.filter { it.lg("id") != latestId }
        col.addView(Ui.label(this, "全部发行版", 15f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 10))
        if (others.isEmpty()) col.addView(Ui.label(this, "没有更多发行版", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, dp(12)) })
        for (r in others) {
            val title = r.s("name").ifBlank { r.s("tag_name") }
            val block = Ui.vbox(this, 0, 0)
            block.setPadding(0, dp(10), 0, dp(12))
            val tt = Ui.label(this, title, 17f, pal.text, true); tt.maxLines = 3; tt.ellipsize = TextUtils.TruncateAt.END; Ui.fills(tt); block.addView(tt)
            val sub = Ui.hbox(this); sub.gravity = Gravity.CENTER_VERTICAL; sub.setPadding(0, dp(6), 0, 0)
            sub.addView(Ui.label(this, U.fmtAgo(r.s("published_at").ifBlank { r.s("created_at") }), 13.5f, pal.fgMuted(), false))
            if (r.optBoolean("prerelease", false)) {
                sub.addView(Ui.hspace(this, 8))
                val pre = Ui.label(this, "预发行", 13.5f, pal.warn, true)
                sub.addView(pre)
            }
            block.addView(sub)
            block.setOnClickListener { push(Scr.Release(s.full, r.s("tag_name"), title, false)) }
            col.addView(block, LinearLayout.LayoutParams(-1, -2))
            col.addView(Ui.divider(this, pal))
        }
    }
    return page
}

fun MainActivity.releaseDetailView(s: Scr.Release, g: Int): View {
    val col = Ui.vbox(this, 20, 10)
    val page = scrollPage(col)
    col.addView(loadingView("正在加载发行详情…"))
    bg({
        val rel = Api.obj(this, "/repos/${s.full}/releases/tags/${Net.urlEnc(s.tag)}", true)
        var sha = ""
        try { sha = Api.obj(this, "/repos/${s.full}/commits/${Net.urlEnc(s.tag)}", true).s("sha") } catch (_: Exception) {}
        Pair(rel, sha)
    }) { data, err ->
        col.removeAllViews()
        if (err != null || data == null) { col.addView(errorView(err ?: "加载发行详情失败") { render() }); return@bg }
        val rel = data.first; val sha = data.second
        val title = rel.s("name").ifBlank { rel.s("tag_name").ifBlank { s.name.ifBlank { s.tag } } }
        col.addView(Ui.label(this, "▣  ${s.full.substringBefore('/')} / ${s.full.substringAfter('/')}", 13.5f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 10))
        val tt = Ui.label(this, title, 25f, pal.text, true)
        tt.setLineSpacing(0f, 1.12f); Ui.fills(tt); col.addView(tt)
        col.addView(Ui.spacer(this, 10))
        if (s.isLatest) col.addView(releaseLatestPill())
        else if (rel.optBoolean("prerelease", false)) col.addView(releasePrePill())
        col.addView(Ui.spacer(this, 12))
        col.addView(releaseAuthorRow(rel, setupReleaseDate(rel.s("published_at").ifBlank { rel.s("created_at") })))
        val body = U.mdToPlain(rel.s("body"))
        if (body.isNotBlank()) {
            col.addView(Ui.spacer(this, 14))
            val bv = Ui.label(this, body.take(12000), 16f, pal.text, false)
            bv.setLineSpacing(dp(3).toFloat(), 1.16f); bv.setTextIsSelectable(true); Ui.fills(bv); col.addView(bv)
        }
        col.addView(Ui.spacer(this, 16))
        val smileRow = Ui.hbox(this)
        val smile = Ui.label(this, "☺", 21f, pal.fgMuted(), false)
        smile.gravity = Gravity.CENTER
        smile.setPadding(0, 0, 0, dp(2))
        smile.background = Ui.rounded(this, pal.card, 22f, pal.border, 1f)
        smile.layoutParams = LinearLayout.LayoutParams(dp(42), dp(42))
        smile.setOnClickListener { toast("已表示支持") }
        smileRow.addView(smile)
        col.addView(smileRow)
        col.addView(Ui.spacer(this, 12))
        col.addView(Ui.divider(this, pal))
        col.addView(Ui.spacer(this, 14))
        col.addView(Ui.label(this, "信息", 15f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 12))
        val shaTxt = sha.take(7).ifBlank { rel.s("target_commitish").take(7) }
        col.addView(Ui.label(this, "●  $shaTxt", 15f, pal.fgMuted(), false).also { it.typeface = Typeface.MONOSPACE })
        col.addView(Ui.spacer(this, 12))
        col.addView(Ui.label(this, "🏷  ${rel.s("tag_name")}", 15f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 12))
        col.addView(Ui.divider(this, pal))
        col.addView(Ui.spacer(this, 14))
        col.addView(Ui.label(this, "资产", 15f, pal.fgMuted(), false))
        col.addView(Ui.spacer(this, 8))
        val assets = rel.ar("assets")?.objs().orEmpty()
        if (assets.isEmpty()) col.addView(Ui.label(this, "此发行版没有附件", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, dp(12)) })
        for (a in assets) {
            val row = Ui.hbox(this); row.gravity = Gravity.CENTER_VERTICAL
            row.setPadding(0, dp(11), 0, dp(11))
            row.addView(Ui.label(this, "▤", 22f, pal.fgMuted(), false), LinearLayout.LayoutParams(dp(28), -2))
            val cc = Ui.vbox(this, 0, 0)
            val nm = Ui.label(this, a.s("name"), 15.5f, pal.text, false)
            nm.maxLines = 2; nm.ellipsize = TextUtils.TruncateAt.END; Ui.fills(nm); cc.addView(nm)
            cc.addView(Ui.spacer(this, 8))
            val sz = Ui.label(this, "▤ ${U.fmtBytes(a.lg("size"))}", 12.5f, pal.fgMuted(), false)
            sz.setPadding(dp(10), dp(4), dp(10), dp(4))
            sz.background = Ui.rounded(this, pal.card, 100f, pal.border, 1f)
            val szRow = Ui.hbox(this); szRow.addView(sz)
            cc.addView(szRow)
            row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(Ui.hspace(this, 8))
            val dots = Ui.label(this, "⋯", 21f, pal.fgMuted(), false)
            dots.setPadding(dp(8), dp(6), dp(4), dp(6))
            dots.setOnClickListener { anchor ->
                val pm = android.widget.PopupMenu(this, anchor)
                pm.menu.add("下载"); pm.menu.add("在浏览器打开"); pm.menu.add("复制下载链接")
                pm.setOnMenuItemClickListener { item ->
                    when (item.title.toString()) {
                        "下载" -> downloadAsset(a.s("browser_download_url"), a.s("name"))
                        "在浏览器打开" -> openBrowser(this, a.s("browser_download_url"))
                        "复制下载链接" -> {
                            val cm = getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                            cm.setPrimaryClip(android.content.ClipData.newPlainText("下载链接", a.s("browser_download_url")))
                            toast("已复制下载链接")
                        }
                    }
                    true
                }
                pm.show()
            }
            row.addView(dots)
            row.setOnClickListener { downloadAsset(a.s("browser_download_url"), a.s("name")) }
            col.addView(row, LinearLayout.LayoutParams(-1, -2))
            col.addView(Ui.divider(this, pal))
        }
        col.addView(Ui.spacer(this, 18))
    }
    return page
}

