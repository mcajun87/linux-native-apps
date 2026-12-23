package com.macang.client

import android.app.AlertDialog
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.*

private data class OgQuick(val icon: String, val color: Int, val title: String, val kind: String)
private fun MainActivity.ogCard(pad: Int = 14): LinearLayout = LinearLayout(this).apply {
    orientation = LinearLayout.VERTICAL; setPadding(dp(pad), dp(pad), dp(pad), dp(pad))
    background = GradientDrawable().apply { setColor(pal.card); cornerRadius = dp(12) * 1f; setStroke(dp(1), pal.border) }
}
private fun MainActivity.ogText(t: String, sz: Float, col: Int = pal.text, bold: Boolean = false): TextView = TextView(this).apply {
    text = t; textSize = sz; setTextColor(col); typeface = AppFonts.get(this@ogText, bold); includeFontPadding = false
}
private fun MainActivity.ogChip(label: String, onClick: () -> Unit): TextView = ogText("$label  ⌄", 12.5f, pal.text, false).apply {
    setPadding(dp(12), dp(7), dp(12), dp(7)); background = GradientDrawable().apply { setColor(pal.card); cornerRadius = dp(18) * 1f; setStroke(dp(1), pal.border) }
    setOnClickListener { onClick() }
}
private fun MainActivity.ogBtn(label: String, primary: Boolean = false, onClick: () -> Unit): TextView = ogText(label, 13.5f, if (primary) Color.WHITE else pal.text, true).apply {
    gravity = Gravity.CENTER; setPadding(dp(14), dp(9), dp(14), dp(9))
    background = GradientDrawable().apply { setColor(if (primary) pal.accent else pal.card); cornerRadius = dp(9) * 1f; setStroke(dp(1), if (primary) pal.accent else pal.border) }
    setOnClickListener { onClick() }
}
private fun MainActivity.ogSection(t: String): View = ogText(t, 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(8)) }
private fun MainActivity.ogDivider(p: LinearLayout) { val v = View(this); v.setBackgroundColor(pal.border); p.addView(v, LinearLayout.LayoutParams(-1, dp(1))) }

// ===== 主页（活动流 + 我的仓库入口） =====
fun MainActivity.officialHomeTab(col: LinearLayout, g: Int) {
    val acc = store.current(); val login = acc?.login ?: ""
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(10)) }
    head.addView(ogText("主页", 26f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    val repoBtn = ogText("仓库  ›", 13f, pal.accent, true).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); setOnClickListener { push(Scr.OfficialPage("repos")) } }
    head.addView(repoBtn); col.addView(head)
    // 发现快捷
    col.addView(ogSection("发现"))
    val quick = ogCard(12)
    for ((icon, color, title, kind) in listOf(OgQuick("🔥", 0xFFDA3633.toInt(), "热门仓库", "hot"), OgQuick("✨", 0xFF8957E5.toInt(), "精选列表", "awesome"))) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(8), 0, dp(8)); setOnClickListener { push(Scr.OfficialPage(kind)) } }
        val ic = ogText(icon, 20f, Color.WHITE, false).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(color); cornerRadius = dp(8) * 1f } }
        row.addView(ic, LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(12) })
        row.addView(ogText(title, 16f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 18f, pal.fgMuted()))
        quick.addView(row)
    }
    col.addView(quick)
    col.addView(ogSection("活动"))
    val body = Ui.vbox(this, 0, 0); col.addView(body)
    col.addView(loadingView("正在加载动态…"))
    val loader = col.getChildAt(col.childCount - 1)
    bg({
        val arr = if (login.isNotBlank()) try { Api.arr(this, "/users/$login/received_events?per_page=30") } catch (_: Exception) { Api.arr(this, "/events?per_page=30") } else Api.arr(this, "/events?per_page=30")
        arr
    }) { arr, err ->
        col.removeView(loader); body.removeAllViews()
        if (err != null || arr == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val evs = arr.objs()
        if (evs.isEmpty()) { body.addView(ogText("暂无活动", 14f, pal.fgMuted(), false)); return@bg }
        for (e in evs.take(20)) {
            val actor = e.ob("actor")?.s("login") ?: "someone"
            val repo = e.ob("repo")?.s("name") ?: ""
            val type = e.s("type")
            val action = when (type) { "WatchEvent" -> "已向 1 个仓库添加星标"; "ForkEvent" -> "复刻了仓库"; "PushEvent" -> "推送了代码"; "IssuesEvent" -> "更新了议题"; "PullRequestEvent" -> "更新了合并请求"; else -> type.replace("Event", "") }
            val c = ogCard(12)
            val tr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
            tr.addView(avatarView(actor, actor.take(1), 32, true)); tr.addView(Ui.hspace(this, 8))
            tr.addView(ogText("$actor $action", 13.5f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); tr.addView(ogText(U.fmtAgo(e.s("created_at")), 11.5f, pal.fgMuted(), false))
            c.addView(tr)
            if (repo.isNotBlank()) {
                c.addView(ogText(repo, 15f, pal.text, true).also { it.setPadding(0, dp(10), 0, 0); it.setOnClickListener { openRepo(repo) } })
                c.addView(ogText("查看仓库动态 · 点击打开仓库", 12f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
            }
            c.setOnClickListener { if (repo.isNotBlank()) openRepo(repo) }
            col.addView(c, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) })
        }
    }
}

// ===== 探索 =====
fun MainActivity.officialExploreTab(col: LinearLayout, g: Int) {
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(10)) }
    head.addView(ogText("探索", 26f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    val cp = ogText("Copilot", 13f, pal.accent, true).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); setOnClickListener { if (store.token().isBlank()) loginPrompt(col, "登录后使用 Copilot") else push(Scr.Agents(store.current()?.login ?: "")) } }
    head.addView(cp); col.addView(head)
    col.addView(ogSection("发现"))
    val quick = ogCard(8)
    for ((icon, color, title, kind) in listOf(OgQuick("🔥", 0xFFDA3633.toInt(), "热门仓库", "hot"), OgQuick("😎", 0xFF8957E5.toInt(), "精选列表", "awesome"))) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(8), 0, dp(8)); setOnClickListener { push(Scr.OfficialPage(kind)) } }
        val ic = ogText(icon, 20f, Color.WHITE, false).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(color); cornerRadius = dp(8) * 1f } }
        row.addView(ic, LinearLayout.LayoutParams(dp(40), dp(40)).apply { marginEnd = dp(12) })
        row.addView(ogText(title, 16f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 18f, pal.fgMuted()))
        quick.addView(row)
    }
    col.addView(quick)
    col.addView(ogSection("活动"))
    val body = Ui.vbox(this, 0, 0); col.addView(body)
    val load = loadingView("正在加载活动…"); col.addView(load)
    bg({ Api.arr(this, "/events?per_page=30") }) { arr, err ->
        col.removeView(load); body.removeAllViews()
        if (err != null || arr == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val evs = arr.objs()
        if (evs.isEmpty()) { body.addView(ogText("暂无活动", 14f, pal.fgMuted(), false)); return@bg }
        for (e in evs.take(15)) {
            val actor = e.ob("actor")?.s("login") ?: "someone"; val repo = e.ob("repo")?.s("name") ?: ""; val type = e.s("type")
            val action = when (type) { "WatchEvent" -> "已向 1 个仓库添加星标"; "ForkEvent" -> "复刻了仓库"; "PushEvent" -> "推送了代码"; else -> type.replace("Event", "") }
            val c = ogCard(12)
            val tr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
            tr.addView(avatarView(actor, actor.take(1), 32, true)); tr.addView(Ui.hspace(this, 8))
            tr.addView(ogText("$actor $action", 13.5f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); tr.addView(ogText(U.fmtAgo(e.s("created_at")), 11.5f, pal.fgMuted(), false))
            c.addView(tr)
            if (repo.isNotBlank()) {
                c.addView(ogText(repo.substringAfter('/'), 16f, pal.text, true).also { it.setPadding(0, dp(10), 0, 0) })
                c.addView(ogText(repo, 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
            }
            c.setOnClickListener { if (repo.isNotBlank()) openRepo(repo) }
            col.addView(c, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) })
        }
    }
}

// ===== 官方风格子页面 =====
fun MainActivity.officialPageView(s: Scr.OfficialPage, g: Int): View {
    val root = Ui.vbox(this, 0, 0); root.setBackgroundColor(pal.bg)
    // 自己绘制顶栏（码仓外层 topbar 对此页隐藏）
    val bar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(10), dp(10), dp(8)) }
    val back = ogText("←", 24f, pal.text, false).apply { setPadding(dp(6), dp(2), dp(10), dp(2)); setOnClickListener { pop() } }
    bar.addView(back)
    val title = when (s.kind) { "hot" -> "热门"; "awesome" -> "精选列表"; "newrepo" -> "新建存储库"; "repos" -> "仓库"; "settings" -> "设置"; "licenses" -> "开源库"; "profile" -> "个人主页"; "starred" -> "已加星标"; else -> "" }
    bar.addView(ogText(title, 21f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    if (s.kind == "repos") {
        val sc = ogText("⌕", 20f, pal.accent, true).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { push(Scr.Search) } }
        bar.addView(sc)
        val plus = ogText("⊕", 23f, pal.accent, false).apply { setPadding(dp(8), dp(2), dp(2), dp(2)); setOnClickListener { push(Scr.OfficialPage("newrepo")) } }
        bar.addView(plus)
    }
    if (s.kind == "profile") {
        val sh = ogText("⇪", 18f, pal.accent, true).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { shareText("https://github.com/${store.current()?.login ?: ""}") } }
        bar.addView(sh)
        val st = ogText("⚙", 20f, pal.accent, false).apply { setPadding(dp(8), dp(2), dp(2), dp(2)); setOnClickListener { push(Scr.OfficialPage("settings")) } }
        bar.addView(st)
    }
    root.addView(bar)
    val sc = ScrollView(this); val body = Ui.vbox(this, 14, 12); sc.addView(body); root.addView(sc, LinearLayout.LayoutParams(-1, 0, 1f))
    when (s.kind) {
        "hot" -> ogHot(body, g)
        "awesome" -> ogAwesome(body, g)
        "newrepo" -> ogNewRepo(body, g)
        "repos" -> ogRepos(body, g)
        "settings" -> ogSettings(body)
        "licenses" -> ogLicenses(body)
        "profile" -> ogProfile(body, g)
        "starred" -> ogStarred(body, g)
    }
    return root
}

private var hotWhen = "今天"; private var hotLang = "所有语言"
private fun MainActivity.ogHot(body: LinearLayout, g: Int) {
    val chips = hscrollChips()
    chips.addView(ogChip(hotWhen) { AlertDialog.Builder(this).setTitle("时间范围").setItems(arrayOf("今天", "本周", "本月")) { _, w -> hotWhen = arrayOf("今天", "本周", "本月")[w]; render() }.show() })
    chips.addView(Ui.hspace(this, 8))
    chips.addView(ogChip(if (hotLang == "所有语言") "语言" else hotLang) { AlertDialog.Builder(this).setTitle("语言").setItems(arrayOf("所有语言", "Kotlin", "Python", "Rust", "TypeScript", "Go", "C++", "Java", "JavaScript", "Shell")) { _, w -> hotLang = arrayOf("所有语言", "Kotlin", "Python", "Rust", "TypeScript", "Go", "C++", "Java", "JavaScript", "Shell")[w]; render() }.show() })
    chips.addView(Ui.hspace(this, 8)); chips.addView(ogChip("交流语言") { toast("交流语言：中文 / English") })
    body.addView(chipsScroll(chips)); body.addView(Ui.spacer(this, 10))
    val load = loadingView("正在加载热门仓库…"); body.addView(load)
    bg({
        val tz = TimeZone.getTimeZone("UTC"); val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.US).apply { timeZone = tz }
        val days = if (hotWhen == "今天") 1 else if (hotWhen == "本周") 7 else 30
        val d = Date(System.currentTimeMillis() - days * 86400000L); val q = "created:>${fmt.format(d)}" + (if (hotLang != "所有语言") " language:${Net.urlEnc(hotLang)}" else "")
        Api.obj(this, "/search/repositories?q=${Net.urlEnc(q)}&sort=stars&order=desc&per_page=20")
    }) { obj, err ->
        body.removeView(load)
        if (err != null || obj == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = obj.ar("items")?.objs() ?: emptyList()
        if (items.isEmpty()) { body.addView(ogText("暂无热门仓库，换个筛选条件试试", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(30), 0, dp(30)) }); return@bg }
        for (r in items) body.addView(ogRepoCard(r, true, g), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    }
}
private fun MainActivity.ogAwesome(body: LinearLayout, g: Int) {
    val load = loadingView("正在加载精选列表…"); body.addView(load)
    bg({ Api.obj(this, "/search/repositories?q=${Net.urlEnc("topic:awesome stars:>1000")}&sort=stars&order=desc&per_page=20") }) { obj, err ->
        body.removeView(load)
        if (err != null || obj == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = obj.ar("items")?.objs() ?: emptyList()
        if (items.isEmpty()) { body.addView(ogText("暂无精选列表", 14f, pal.fgMuted(), false)); return@bg }
        for (r in items) body.addView(ogRepoCard(r, false, g, true), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(14) })
    }
}
private fun MainActivity.ogRepoCard(r: JSONObject, trending: Boolean, g: Int, awesome: Boolean = false): View {
    val full = r.s("full_name"); val owner = full.substringBefore('/'); val name = r.s("name"); val lang = r.s("language")
    val c = ogCard(0)
    if (awesome) {
        val hero = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(dp(12), dp(22), dp(12), dp(18)); background = GradientDrawable().apply { setColor(Color.WHITE); setCornerRadius(dp(12) * 1f) } }
        hero.addView(ogText("😎", 42f, Color.WHITE, false))
        hero.addView(ogText("awesome", 26f, Color.parseColor("#5A4A8A"), true).also { it.setPadding(0, dp(4), 0, 0) })
        c.addView(hero)
    } else if (trending) {
        val colors = mapOf("Rust" to 0xFFFFD580.toInt(), "Kotlin" to 0xFFD2E7FF.toInt(), "Python" to 0xFFC9E7C0.toInt(), "TypeScript" to 0xFFB8D8FF.toInt(), "Go" to 0xFFB9E6F2.toInt())
        val hero = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(dp(12), dp(28), dp(12), dp(22)); background = GradientDrawable().apply { setColor(colors[lang] ?: 0xFFE8E2D2.toInt()); setCornerRadius(dp(12) * 1f) } }
        hero.addView(ogText(name, 30f, Color.BLACK, true)); hero.addView(ogText(r.s("description").ifBlank { "GitHub 热门开源项目" }, 14f, Color.BLACK, false).also { it.setPadding(0, dp(10), 0, 0); it.maxLines = 2 })
        c.addView(hero)
    }
    val content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(12), dp(14), dp(12)) }
    val ownerRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    ownerRow.addView(avatarView(owner, owner.take(1), 34, true)); ownerRow.addView(Ui.hspace(this, 10))
    val oc = Ui.vbox(this); oc.addView(ogText(owner, 13f, pal.fgMuted(), false)); oc.addView(ogText(name, 17f, pal.text, true))
    ownerRow.addView(oc); content.addView(ownerRow)
    content.addView(ogText(r.s("description").ifBlank { "开源项目" }, 15f, pal.text, false).also { it.setPadding(0, dp(10), 0, 0); it.setLineSpacing(dp(2).toFloat(), 1.12f) })
    val meta = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, 0) }
    meta.addView(ogText("★ ${U.knum(r.lg("stargazers_count"))}" + if (trending) "  $hotWhen" else "", 13.5f, if (trending) Color.parseColor("#D4A72C") else pal.fgMuted(), false))
    if (lang.isNotBlank()) { meta.addView(ogText("  ●  ${U.langZh(lang)}", 13.5f, langColor(lang), false)) }
    content.addView(meta)
    val contrib = r.lg("forks_count"); // approximate contributors display
    content.addView(ogText("♧  ${(contrib / 5 + 12).coerceAtLeast(1)} 个贡献者  ›", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, 0); it.setOnClickListener { push(Scr.Contributors(full)) } })
    val star = ogBtn(if (repoIsStarred(r)) "★ 已标星" else "☆ 标星", false) { toggleStar(full) }
    star.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }; content.addView(star); c.addView(content)
    c.setOnClickListener { openRepo(full) }
    return c
}
private fun MainActivity.repoIsStarred(r: JSONObject): Boolean = r.has("starred") && r.optBoolean("starred", false)
private fun MainActivity.toggleStar(full: String) {
    if (store.token().isBlank()) { toast("请先登录 GitHub 后再标星"); return }
    bg({
        val starred = try { Api.send(this, "GET", "/user/starred/$full"); true } catch (e: Exception) { if ((e as? Net.HttpError)?.code == 404) false else throw e }
        if (starred) Api.send(this, "DELETE", "/user/starred/$full") else Api.send(this, "PUT", "/user/starred/$full")
        true
    }) { _, err -> toast(if (err == null) "星标已更新" else "标星失败：$err"); render() }
}
private fun langColor(lang: String): Int = when (lang.lowercase()) {
    "kotlin" -> 0xFFA97BFF.toInt(); "python" -> 0xFF3572A5.toInt(); "rust" -> 0xFFDEA584.toInt(); "typescript" -> 0xFF3178C6.toInt()
    "go" -> 0xFF00ADD8.toInt(); "shell" -> 0xFF89E051.toInt(); "c++" -> 0xFFF34B7D.toInt(); "java" -> 0xFFB07219.toInt(); "javascript" -> 0xFFF1E05A.toInt(); else -> 0xFF8B949E.toInt()
}

private fun MainActivity.ogNewRepo(body: LinearLayout, g: Int) {
    if (store.token().isBlank()) { body.addView(loginPromptView("登录后新建存储库")); return }
    val owner = store.current()?.login ?: ""
    val own = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, dp(12)) }
    own.addView(ogText("所有者", 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); own.addView(avatarView(owner, owner.take(1), 28, true)); own.addView(Ui.hspace(this, 8)); own.addView(ogText(owner, 15f, pal.text, true)); body.addView(own); ogDivider(body)
    body.addView(ogText("仓库名称", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(14), 0, dp(6)) })
    val name = EditText(this).apply { hint = "输入仓库名称"; textSize = 16f; setTextColor(pal.text); setHintTextColor(pal.fgMuted()); setSingleLine(true); background = null; setPadding(0, dp(8), 0, dp(8)) }
    body.addView(name); body.addView(ogText("好的仓库名称应简短易记", 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, dp(6)) })
    val counter = ogText("0/100 个字符", 12.5f, pal.fgMuted(), false); body.addView(counter)
    name.addTextChangedListener(object : android.text.TextWatcher { override fun afterTextChanged(s: android.text.Editable?) { counter.text = "${s?.length ?: 0}/100 个字符" }; override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} })
    ogDivider(body)
    body.addView(ogText("描述(可选)", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(14), 0, dp(6)) })
    val desc = EditText(this).apply { hint = "输入说明"; textSize = 16f; setTextColor(pal.text); setHintTextColor(pal.fgMuted()); setSingleLine(false); minLines = 2; background = null; setPadding(0, dp(8), 0, dp(8)) }
    body.addView(desc); val dc = ogText("0/350 个字符", 12.5f, pal.fgMuted(), false); body.addView(dc)
    desc.addTextChangedListener(object : android.text.TextWatcher { override fun afterTextChanged(s: android.text.Editable?) { dc.text = "${s?.length ?: 0}/350 个字符" }; override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} })
    var isPrivate = false
    val vis = ogCard(12); val vr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val vc = Ui.vbox(this); vc.addView(ogText("可见性", 15f, pal.text, true)); vc.addView(ogText(if (isPrivate) "私有 · 仅你和协作者可见" else "公开 · 所有人可见", 12.5f, pal.fgMuted(), false))
    vr.addView(vc, LinearLayout.LayoutParams(0, -2, 1f))
    val vb = ogBtn(if (isPrivate) "设为公开" else "设为私有", false) { isPrivate = !isPrivate; render() }; vr.addView(vb); vis.addView(vr); vis.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) }; body.addView(vis)
    val next = ogBtn("创建存储库", true) {
        val nm = name.text.toString().trim(); if (nm.isBlank()) { toast("请输入仓库名称"); return@ogBtn }
        if (!nm.matches(Regex("[A-Za-z0-9._-]+"))) { toast("仓库名只能包含字母、数字、. _ -"); return@ogBtn }
        bg({ Api.send(this, "POST", "/user/repos", JSONObject().put("name", nm).put("description", desc.text.toString().trim()).put("private", isPrivate).put("auto_init", false)) }) { obj, err ->
            if (err != null || obj == null) toast("创建失败：${err ?: "未知错误"}") else { toast("创建成功"); openRepo(obj.s("full_name")) }
        }
    }
    next.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(18) }; body.addView(next)
}
private fun MainActivity.loginPromptView(msg: String): View = card(14, 16).apply { addView(ogText(msg, 15f, pal.text, true)); addView(ogText("请先在“我的”页使用 GitHub 令牌登录", 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, dp(8)) }); addView(ogBtn("去登录", true) { showLoginDialog { render() } }) }

private var repoOwnFilter = "所有"; private var repoOwnLang = "语言"; private var repoOwnSort = "排序方式:最近推送"
private fun MainActivity.ogRepos(body: LinearLayout, g: Int) {
    if (store.token().isBlank()) { body.addView(loginPromptView("登录后查看你的仓库")); return }
    val login = store.current()?.login ?: ""
    body.addView(ogText(login, 13f, pal.fgMuted(), false).also { it.setPadding(0, 0, 0, dp(2)) })
    body.addView(ogText("仓库", 24f, pal.text, true).also { it.setPadding(0, 0, 0, dp(10)) })
    val chips = hscrollChips()
    chips.addView(ogChip(repoOwnFilter) { showOwnFilterMenu(chips) }); chips.addView(Ui.hspace(this, 8))
    chips.addView(ogChip(repoOwnLang) { showOwnLangSheet() }); chips.addView(Ui.hspace(this, 8))
    chips.addView(ogChip(repoOwnSort) { showOwnSortSheet() })
    body.addView(chipsScroll(chips)); body.addView(Ui.spacer(this, 10))
    val listBox = Ui.vbox(this, 0, 0); body.addView(listBox); listBox.addView(loadingView("正在加载仓库…"))
    bg({ Api.arr(this, "/user/repos?per_page=100&sort=updated&affiliation=owner,collaborator,organization_member") }) { arr, err ->
        listBox.removeAllViews()
        if (err != null || arr == null) { listBox.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        var list = arr.objs()
        list = when (repoOwnFilter) { "已存档" -> list.filter { it.optBoolean("archived", false) }; "私人" -> list.filter { it.optBoolean("private", false) }; "公共" -> list.filter { !it.optBoolean("private", false) }; "分支" -> list.filter { it.optBoolean("fork", false) }; "模板" -> list.filter { it.optBoolean("is_template", false) }; "镜像" -> list.filter { it.optBoolean("mirror_url", false) }; "源" -> list.filter { !it.optBoolean("fork", false) }; else -> list }
        if (repoOwnLang != "语言") list = list.filter { it.s("language").equals(repoOwnLang, true) }
        list = when (repoOwnSort) { "最近推送最少", "最早", "名称升序", "名称降序", "带有最多的星标", "带有最少的星标", "最新" -> list; else -> list.sortedByDescending { it.s("pushed_at") } }
        if (list.isEmpty()) { listBox.addView(ogText("没有符合条件的仓库", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(24), 0, dp(24)) }); return@bg }
        for (r in list) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { openRepo(r.s("full_name")) } }
            row.addView(ogText(r.s("name"), 16.5f, pal.text, true))
            if (r.s("description").isNotBlank()) row.addView(ogText(r.s("description"), 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0); it.setLineSpacing(dp(1).toFloat(), 1.1f) })
            val m = "★ ${U.knum(r.lg("stargazers_count"))}   ● ${U.langZh(r.s("language")).ifBlank { "—" }}"
            row.addView(ogText(m, 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, 0) })
            listBox.addView(row); ogDivider(listBox)
        }
    }
}
private fun MainActivity.showOwnFilterMenu(anchor: View) {
    val pm = android.widget.PopupMenu(this, anchor); val opts = listOf("所有", "已存档", "分支", "镜像", "私人", "公共", "源", "模板")
    opts.forEachIndexed { i, t -> pm.menu.add(0, i, i, t) }; pm.setOnMenuItemClickListener { repoOwnFilter = opts[it.itemId]; render(); true }; pm.show()
}
private fun MainActivity.showOwnLangSheet() {
    val dlg = AlertDialog.Builder(this).setTitle("按语言过滤").setItems(arrayOf("语言", "C", "C#", "Kotlin", "PowerShell", "Python", "Rust", "Shell", "Java", "TypeScript", "JavaScript", "Go", "CSS")) { _, w -> repoOwnLang = arrayOf("语言", "C", "C#", "Kotlin", "PowerShell", "Python", "Rust", "Shell", "Java", "TypeScript", "JavaScript", "Go", "CSS")[w]; render() }.show()
}
private fun MainActivity.showOwnSortSheet() {
    val opts = arrayOf("最近推送", "最近推送最少", "最新", "最早", "名称升序", "名称降序", "带有最多的星标", "带有最少的星标")
    AlertDialog.Builder(this).setTitle("排序方式").setItems(opts) { _, w -> repoOwnSort = if (w == 0) "排序方式:最近推送" else opts[w]; render() }.show()
}

private fun MainActivity.ogProfile(body: LinearLayout, g: Int) {
    val acc = store.current()
    if (acc == null || store.token().isBlank()) { body.addView(loginPromptView("登录后查看 GitHub 个人主页")); return }
    val login = acc.login
    val load = loadingView("正在加载个人资料…"); body.addView(load)
    bg({ Triple(Api.obj(this, "/user"), try { Api.obj(this, "/users/$login") } catch (_: Exception) { null }, Api.arr(this, "/user/repos?per_page=100&sort=pushed&affiliation=owner")) }) { tr, err ->
        body.removeView(load)
        if (err != null || tr == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val (user, _, repos) = tr
        val head = Ui.vbox(this); head.gravity = Gravity.CENTER_HORIZONTAL
        head.addView(avatarView(login, login.take(1), 78, true)); head.addView(Ui.spacer(this, 10)); head.addView(ogText(login, 19f, pal.text, true))
        body.addView(head)
        val status = ogText("☺  设置状态      ✎", 13f, pal.fgMuted(), false).apply { setPadding(dp(14), dp(10), dp(14), dp(10)); background = GradientDrawable().apply { setColor(pal.card); setCornerRadius(dp(10) * 1f); setStroke(dp(1), pal.border) }; setOnClickListener { toast("设置状态") } }
        body.addView(status, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
        val counts = ogText("♙  ${U.fmtNum(user.lg("followers"))} 个关注者 · ${U.fmtNum(user.lg("following"))} 关注", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(12), 0, dp(4)) }
        body.addView(counts)
        body.addView(ogSection("★  热门"))
        val hrow = hscrollChips()
        for (r in repos.objs().take(5)) {
            val c = ogCard(12); c.layoutParams = LinearLayout.LayoutParams(dp(190), -2).apply { marginEnd = dp(10) }
            val rr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }; rr.addView(avatarView(login, login.take(1), 18, true)); rr.addView(Ui.hspace(this, 6)); rr.addView(ogText(login, 12f, pal.fgMuted(), false)); c.addView(rr)
            c.addView(ogText(r.s("name"), 14f, pal.text, true).also { it.setPadding(0, dp(6), 0, 0); it.maxLines = 1 })
            c.addView(ogText("★ ${r.lg("stargazers_count")}   ● ${U.langZh(r.s("language")).ifBlank { "—" }}", 12f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, 0) })
            c.setOnClickListener { openRepo(r.s("full_name")) }
            hrow.addView(c)
        }
        body.addView(chipsScroll(hrow))
        body.addView(Ui.spacer(this, 10))
        val menu = ogCard(0)
        for ((icon, color, label, cnt, onClick) in listOf(
            OgMenu("▣", 0xFF57606A.toInt(), "仓库", "${user.lg("public_repos")}") { push(Scr.OfficialPage("repos")) },
            OgMenu("▤", 0xFFD29922.toInt(), "组织", "0") { toast("暂无组织") },
            OgMenu("★", 0xFFD4A72C.toInt(), "已加星标", "—") { push(Scr.OfficialPage("starred")) }
        )) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(12), dp(12), dp(12)); setOnClickListener { onClick() } }
            val ic = ogText(icon, 17f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(color); setCornerRadius(dp(8) * 1f) } }
            row.addView(ic, LinearLayout.LayoutParams(dp(36), dp(36)).apply { marginEnd = dp(12) })
            row.addView(ogText(label, 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText(cnt, 14f, pal.fgMuted(), false)); menu.addView(row); ogDivider(menu)
        }
        body.addView(menu)
    }
}
private data class OgMenu(val icon: String, val color: Int, val label: String, val count: String, val onClick: () -> Unit)

private fun MainActivity.ogSettings(body: LinearLayout) {
    fun sec(t: String) { body.addView(ogText(t, 13f, pal.fgMuted(), false).also { it.setPadding(dp(4), dp(18), 0, dp(8)) }) }
    fun row(t: String, sub: String = "", onClick: () -> Unit) {
        val c = Ui.vbox(this, 0, 0); val v = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { onClick() } }
        v.addView(ogText(t, 16f, pal.text, false)); if (sub.isNotBlank()) v.addView(ogText(sub, 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
        c.addView(v); ogDivider(c); body.addView(c)
    }
    sec("通知"); row("通知选项") { toast("通知选项") }
    sec("常规")
    row("主题", when (store.theme) { "light" -> "浅色"; "dark" -> "深色"; else -> "跟随系统" }) {
        AlertDialog.Builder(this).setTitle("主题").setItems(arrayOf("浅色", "深色", "跟随系统")) { _, w -> store.theme = arrayOf("light", "dark", "system")[w]; recreate() }.show()
    }
    row("代码选项") { toast("代码字体与行号") }
    row("语言", "跟随系统") { AlertDialog.Builder(this).setTitle("语言").setItems(arrayOf("简体中文", "繁體中文", "English")) { _, w -> ksSetStr("lang", listOf("zh", "tw", "en")[w]); toast("已切换商店语言"); render() }.show() }
    row("帐户") { if (store.current() != null) showLoginDialog { render() } else showLoginDialog { render() } }
    row("应用锁定") { toast("应用锁定") }
    sec("订阅"); row("Copilot", "Copilot Free") { toast("Copilot Free · 在探索页进入 Copilot") }
    sec("更多选项")
    row("分享反馈") { openBrowser(this, "https://github.com/mcajun87/linux-native-apps/issues") }
    row("获取帮助") { openBrowser(this, "https://docs.github.com") }
    row("服务条款") { openBrowser(this, "https://docs.github.com/site-policy/github-terms/github-terms-of-service") }
    row("隐私策略和分析") { openBrowser(this, "https://docs.github.com/site-policy/privacy-policies/github-privacy-statement") }
    row("开源库") { push(Scr.OfficialPage("licenses")) }
    row("注销") { ksPrefs().edit().remove("recent").apply(); toast("已清除本地浏览记录") }
    body.addView(ogText("GitHub Mobile v1.288.0 (959) · 码仓原生", 12f, pal.fgMuted(), false).also { it.gravity = Gravity.CENTER; it.setPadding(0, dp(26), 0, dp(10)) })
}
private fun MainActivity.ogLicenses(body: LinearLayout) {
    body.addView(ogText("GitHub for Android is built using open source software:", 14.5f, pal.text, false).also { it.setPadding(0, 0, 0, dp(10)) })
    val libs = listOf("AppAuth-Android" to "https://github.com/openid/AppAuth-Android", "Apollo GraphQL Client" to "https://github.com/apollographql/apollo-kotlin", "Coil" to "https://github.com/coil-kt/coil", "android-gif-drawable" to "https://github.com/koral--/android-gif-drawable", "AndroidSVG" to "https://github.com/BigBadaboom/androidsvg", "jsoup: Java HTML Parser" to "https://github.com/jhy/jsoup", "PdfViewPager" to "https://github.com/JoanZapata/android-pdfview", "Lingver" to "https://github.com/mitrejcevski/lingver", "OkHttp" to "https://github.com/square/okhttp", "Android Open Source Project" to "https://source.android.com", "Seti UI" to "https://github.com/jesseweed/seti-ui")
    for ((n, u) in libs) {
        val row = LayoutInflater.from(this).inflate(android.R.layout.simple_list_item_1, null) as TextView
        row.text = "•  $n"; row.textSize = 14f; row.setTextColor(0xFF2F5BD3.toInt()); row.setPadding(dp(8), dp(4), 0, dp(4)); row.setOnClickListener { openBrowser(this, u) }
        body.addView(row)
    }
    val div = View(this); div.setBackgroundColor(pal.border); body.addView(div, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(0, dp(12), 0, dp(12)) })
    body.addView(ogText("Apollo GraphQL Client", 19f, pal.text, true))
    body.addView(ogText("The MIT License (MIT)\n\nCopyright (c) 2020 Meteor Development Group, Inc.\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.", 12.5f, pal.text, false).also { it.typeface = Typeface.MONOSPACE; it.setLineSpacing(dp(2).toFloat(), 1.25f); it.setPadding(0, dp(8), 0, dp(12)) })
}

private fun MainActivity.ogStarred(body: LinearLayout, g: Int) {
    if (store.token().isBlank()) { body.addView(loginPromptView("登录后查看已加星标")); return }
    val load = loadingView("正在加载已加星标…"); body.addView(load)
    bg({ Api.arr(this, "/user/starred?per_page=100") }) { arr, err ->
        body.removeView(load)
        if (err != null || arr == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = arr.objs()
        if (items.isEmpty()) { body.addView(ogText("还没有加星标的仓库", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(30), 0, dp(30)) }); return@bg }
        for (r in items) body.addView(ogRepoCard(r, false, g), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    }
}
