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

// ===== 主页（GitHub 官方「我的工作」布局） =====
private fun MainActivity.ogPrefBool(k: String, d: Boolean = true) = getSharedPreferences("og_prefs", Context.MODE_PRIVATE).getBoolean(k, d)
private fun MainActivity.ogPrefSet(k: String, v: Boolean) { getSharedPreferences("og_prefs", Context.MODE_PRIVATE).edit().putBoolean(k, v).apply() }
private fun MainActivity.ogPrefStr(k: String, d: String = "") = getSharedPreferences("og_prefs", Context.MODE_PRIVATE).getString(k, d) ?: d
private fun MainActivity.ogPrefSetStr(k: String, v: String) { getSharedPreferences("og_prefs", Context.MODE_PRIVATE).edit().putString(k, v).apply() }

fun MainActivity.officialHomeTab(col: LinearLayout, g: Int) {
    val acc = store.current(); val login = acc?.login ?: ""
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(8)) }
    head.addView(ogText("主页", 27f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    fun topIcon(t: String, onClick: () -> Unit): TextView = ogText(t, 20f, pal.accent, true).apply { setPadding(dp(9), dp(4), dp(9), dp(6)); setOnClickListener { onClick() } }
    head.addView(topIcon("⌕") { push(Scr.Search) })
    head.addView(topIcon("↻") { Api.clearCache(); render() })
    val plus = topIcon("⊕") {}; plus.setOnClickListener { showHomePlusMenu(plus) }; head.addView(plus)
    if (login.isNotBlank()) head.addView(avatarView(login, login.take(1), 30, true).also { it.setOnClickListener { push(Scr.OfficialPage("profile")) } })
    col.addView(head)
    val workTitle = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(8), dp(4), dp(6)) }
    workTitle.addView(ogText("我的工作", 18f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    val more = ogText("···", 20f, pal.fgMuted(), true).apply { setPadding(dp(8), 0, dp(4), dp(6)); setOnClickListener { showHomeMoreMenu(it) } }
    workTitle.addView(more); col.addView(workTitle)
    val enabled = ogPrefStr("work_enabled", "issues,pulls,discussions,projects,repos,orgs,starred").split(",").toSet()
    data class WorkItem(val key: String, val icon: String, val color: Int, val title: String, val action: () -> Unit)
    val all = listOf(
        WorkItem("issues", "◎", 0xFF2DA44E.toInt(), "议题") { push(Scr.OfficialPage("issues")) },
        WorkItem("pulls", "⑂", 0xFF1F883D.toInt(), "拉取请求") { push(Scr.OfficialPage("pulls")) },
        WorkItem("discussions", "▣", 0xFF8250DF.toInt(), "讨论") { toast("讨论") },
        WorkItem("projects", "▦", 0xFF57606A.toInt(), "项目") { toast("项目") },
        WorkItem("repos", "▤", 0xFF57606A.toInt(), "排名靠前的存储库") { push(Scr.OfficialPage("repos")) },
        WorkItem("orgs", "▥", 0xFFD29922.toInt(), "组织") { toast("暂无组织") },
        WorkItem("starred", "★", 0xFFD4A72C.toInt(), "已加星标") { push(Scr.OfficialPage("starred")) }
    )
    for (w in all.filter { it.key in enabled }) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(11), dp(4), dp(11)); setOnClickListener { w.action() } }
        val ic = ogText(w.icon, 17f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(w.color); cornerRadius = dp(8) * 1f } }
        row.addView(ic, LinearLayout.LayoutParams(dp(38), dp(38)).apply { marginEnd = dp(14) })
        row.addView(ogText(w.title, 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); col.addView(row)
    }
    val div = View(this); div.setBackgroundColor(pal.border); col.addView(div, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(4), dp(14), dp(4), dp(14)) })
    col.addView(ogText("收藏夹", 18f, pal.text, true).also { it.setPadding(dp(4), 0, 0, dp(10)) })
    col.addView(ogText("将仓库加入收藏夹以便随时快速访问，而无需搜索", 14f, pal.fgMuted(), false).also { it.setPadding(dp(4), 0, 0, dp(12)) })
    val add = ogBtn("添加收藏", false) { showAddFavoriteDialog() }; add.layoutParams = LinearLayout.LayoutParams(-1, -2); col.addView(add)
    col.addView(ogText("快捷链接", 18f, pal.text, true).also { it.setPadding(dp(4), dp(24), 0, dp(6)) })
    val links = ogCard(0)
    for ((t, kind) in listOf("创建议题" to "issue", "新建存储库" to "newrepo", "已加星标" to "starred", "热门仓库" to "hot")) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(12), dp(12), dp(12)); setOnClickListener { if (kind == "issue") showCreateIssueDialog() else push(Scr.OfficialPage(kind)) } }
        row.addView(ogText("›", 18f, pal.accent, true), LinearLayout.LayoutParams(dp(22), -2)); row.addView(ogText(t, 14.5f, pal.accent, false)); links.addView(row); ogDivider(links)
    }
    col.addView(links)
    col.addView(Ui.spacer(this, 70))
    val fab = ogText("☁  新建会话", 14f, Color.WHITE, true).apply { setPadding(dp(14), dp(11), dp(14), dp(11)); background = GradientDrawable().apply { setColor(Color.parseColor("#1F2328")); cornerRadius = dp(4) * 1f }; setOnClickListener { if (login.isBlank()) showLoginDialog { render() } else push(Scr.Agents(login)) } }
    col.addView(fab, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.END; rightMargin = dp(4) })
}
private fun MainActivity.showHomePlusMenu(anchor: View) {
    val pm = android.widget.PopupMenu(this, anchor); pm.menu.add(0, 0, 0, "◎  创建议题"); pm.menu.add(0, 1, 1, "▤  新建存储库")
    pm.setOnMenuItemClickListener { if (it.itemId == 0) showCreateIssueDialog() else push(Scr.OfficialPage("newrepo")); true }; pm.show()
}
private fun MainActivity.showHomeMoreMenu(anchor: View) {
    val pm = android.widget.PopupMenu(this, anchor); pm.menu.add(0, 0, 0, "编辑我的工作"); pm.setOnMenuItemClickListener { push(Scr.OfficialPage("workedit")); true }; pm.show()
}
private fun MainActivity.showAddFavoriteDialog() {
    val input = EditText(this).apply { hint = "owner/repo"; setText("mcajun87/linux-native-apps") }
    val box = FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(input) }
    AlertDialog.Builder(this).setTitle("添加收藏").setMessage("输入仓库完整名称 owner/repo").setView(box).setPositiveButton("添加") { _, _ ->
        val f = input.text.toString().trim().ifBlank { "mcajun87/linux-native-apps" }
        val l = ksList("favs"); if (!l.contains(f)) l.add(f); ksSaveList("favs", l)
        toast("已添加到收藏夹"); render()
    }.setNegativeButton("取消", null).show()
}
private fun MainActivity.showCreateIssueDialog() {
    if (store.token().isBlank()) { toast("请先登录 GitHub"); return }
    val box = Ui.vbox(this, 20, 8)
    val repo = EditText(this).apply { hint = "仓库 owner/repo"; setSingleLine(true) }; val title = EditText(this).apply { hint = "议题标题"; setSingleLine(true) }; val desc = EditText(this).apply { hint = "描述"; minLines = 3 }
    box.addView(repo); box.addView(title); box.addView(desc)
    AlertDialog.Builder(this).setTitle("创建议题").setView(box).setPositiveButton("创建") { _, _ ->
        val r = repo.text.toString().trim(); val t = title.text.toString().trim()
        if (r.isBlank() || t.isBlank()) { toast("请填写仓库和标题"); return@setPositiveButton }
        bg({ Api.send(this, "POST", "/repos/$r/issues", JSONObject().put("title", t).put("body", desc.text.toString())) }) { _, err -> toast(if (err == null) "议题已创建" else "创建失败：$err") }
    }.setNegativeButton("取消", null).show()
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
    bg({ Api.arr(this, "/events?per_page=20") }) { arr, err ->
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
    val title = when (s.kind) { "hot" -> "热门"; "awesome" -> "精选列表"; "newrepo" -> "新建存储库"; "repos" -> "仓库"; "settings" -> "设置"; "licenses" -> "开源库"; "profile" -> "个人主页"; "starred" -> "已加星标"; "privacy" -> "隐私策略和分析"; "copilot" -> "Copilot"; "applock" -> "应用锁定"; "accounts" -> "帐户"; "codeoptions" -> "代码选项"; "notifications" -> "通知"; "worked it" -> "编辑我的工作"; "issues" -> "议题"; "pulls" -> "拉取请求"; "copilot_filters" -> "筛选器设置"; "copilot_env" -> "Copilot 环境设置"; "store_settings" -> "设置"; else -> "" }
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
        val st = ogText("⚙", 20f, pal.accent, false).apply { setPadding(dp(8), dp(2), dp(2), dp(2)); setOnClickListener { openRoot(4) } }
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
        "privacy" -> ogPrivacy(body)
        "copilot" -> ogCopilot(body)
        "applock" -> ogAppLock(body)
        "accounts" -> ogAccounts(body)
        "codeoptions" -> ogCodeOptions(body)
        "notifications" -> ogNotifications(body)
        "worked it" -> ogWorkEdit(body)
        "issues" -> ogIssueSearch(body, false)
        "pulls" -> ogIssueSearch(body, true)
        "copilot_filters" -> ogCopilotFilters(body)
        "copilot_env" -> ogCopilotEnv(body)
        "store_settings" -> ogSettings(body)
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
    bg({ Api.arr(this, "/user/repos?per_page=30&sort=updated&affiliation=owner,collaborator,organization_member") }) { arr, err ->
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
    bg({ Triple(Api.obj(this, "/user"), try { Api.obj(this, "/users/$login") } catch (_: Exception) { null }, Api.arr(this, "/user/repos?per_page=30&sort=pushed&affiliation=owner")) }) { tr, err ->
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


private fun MainActivity.ogStoreSettings(body: LinearLayout) {
    body.addView(ogText("商店设置", 24f, pal.text, true).also { it.setPadding(dp(2), 0, 0, dp(12)) })
    ogStoreSettingsBody(body)
}
private fun MainActivity.ogStoreSettingsBody(body: LinearLayout) {
    val platforms = listOf("Android", "Windows", "macOS", "Linux", "所有平台")
    val cats = listOf("全部", "人工智能", "隐私", "网络", "媒体", "社交", "阅读", "工具")
    val layouts = listOf("列表", "网格")
    val langs = listOf("简体中文", "繁體中文", "English")
    body.addView(ogSection("商店"))
    val card = ogCard(0)
    fun row(title: String, value: String, pick: () -> Unit) {
        val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(13), dp(14), dp(13)); setOnClickListener { pick() } }
        r.addView(ogText(title, 14.5f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
        r.addView(ogText(value, 13f, pal.accent, false).also { it.setPadding(dp(8), 0, dp(6), 0) })
        r.addView(ogText("›", 18f, pal.fgMuted(), false)); card.addView(r); ogDivider(card)
    }
    row("默认平台", ksStr("platform", "Android")) {
        ogRadioSheet("默认平台", platforms, platforms.indexOf(ksStr("platform", "Android")).coerceAtLeast(0)) { idx -> ksSetStr("platform", platforms[idx]); render() }
    }
    row("默认分类", ksStr("cat", "全部")) {
        ogRadioSheet("默认分类", cats, cats.indexOf(ksStr("cat", "全部")).coerceAtLeast(0)) { idx -> ksSetStr("cat", cats[idx]); render() }
    }
    row("卡片布局", if (ksStr("layout", "list") == "grid") "网格" else "列表") {
        ogRadioSheet("卡片布局", layouts, if (ksStr("layout", "list") == "grid") 1 else 0) { idx -> ksSetStr("layout", if (idx == 1) "grid" else "list"); render() }
    }
    row("商店语言", when (ksStr("lang", "zh")) { "en" -> "English"; "tw" -> "繁體中文"; else -> "简体中文" }) {
        ogRadioSheet("商店语言", langs, when (ksStr("lang", "zh")) { "en" -> 2; "tw" -> 1; else -> 0 }) { idx -> ksSetStr("lang", listOf("zh", "tw", "en")[idx]); render() }
    }
    body.addView(card)
    body.addView(ogSection("本地数据"))
    val clear = ogCard(0)
    val r1 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(13), dp(14), dp(13)); setOnClickListener { ksSaveList("favs", emptyList()); toast("已清空收藏"); render() } }
    r1.addView(ogText("清空商店收藏", 14.5f, pal.red, false), LinearLayout.LayoutParams(0, -2, 1f)); r1.addView(ogText("${ksList("favs").size} 个", 13f, pal.fgMuted(), false)); clear.addView(r1); ogDivider(clear)
    val r2 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(13), dp(14), dp(13)); setOnClickListener { ksSaveList("recent", emptyList()); toast("已清空最近查看"); render() } }
    r2.addView(ogText("清空最近查看", 14.5f, pal.red, false), LinearLayout.LayoutParams(0, -2, 1f)); r2.addView(ogText("${ksList("recent").size} 条", 13f, pal.fgMuted(), false)); clear.addView(r2)
    body.addView(clear)
    body.addView(ogText("商店数据来自 GitHub 搜索与仓库信息；界面统一使用码仓 Material You 风格。", 12.5f, pal.fgMuted(), false).also { it.setPadding(dp(4), dp(14), dp(4), 0); it.setLineSpacing(dp(2).toFloat(), 1.15f) })
}

private fun MainActivity.ogSettings(body: LinearLayout) {
    fun sec(t: String) { body.addView(ogText(t, 13f, pal.fgMuted(), false).also { it.setPadding(dp(4), dp(18), 0, dp(8)) }) }
    fun row(t: String, sub: String = "", onClick: () -> Unit) {
        val c = Ui.vbox(this, 0, 0); val v = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { onClick() } }
        v.addView(ogText(t, 16f, pal.text, false)); if (sub.isNotBlank()) v.addView(ogText(sub, 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
        c.addView(v); ogDivider(c); body.addView(c)
    }
    sec("通知"); row("通知选项") { push(Scr.OfficialPage("notifications")) }
    sec("常规")
    row("主题", when (store.theme) { "light" -> "浅色"; "dark" -> "深色"; else -> "跟随系统" }) { ogRadioSheet("主题", listOf("浅色", "深色", "跟随系统"), when (store.theme) { "light" -> 0; "dark" -> 1; else -> 2 }) { w -> store.theme = arrayOf("light", "dark", "system")[w]; recreate() } }
    row("代码选项") { push(Scr.OfficialPage("codeoptions")) }
    row("语言", "跟随系统") { ogLanguageSheet() }
    row("帐户") { push(Scr.OfficialPage("accounts")) }
    row("应用锁定") { push(Scr.OfficialPage("applock")) }
    sec("订阅"); row("Copilot", "Copilot Free") { push(Scr.OfficialPage("copilot")) }
    sec("更多选项")
    row("分享反馈") { openBrowser(this, "https://github.com/mcajun87/linux-native-apps/issues") }
    row("获取帮助") { openBrowser(this, "https://docs.github.com") }
    row("服务条款") { openBrowser(this, "https://docs.github.com/site-policy/github-terms/github-terms-of-service") }
    row("隐私策略和分析") { push(Scr.OfficialPage("privacy")) }
    row("开源库") { push(Scr.OfficialPage("licenses")) }
    row("注销") { ksPrefs().edit().remove("recent").apply(); toast("已清除本地浏览记录") }
    ogStoreSettingsBody(body)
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
    bg({ Api.arr(this, "/user/starred?per_page=30") }) { arr, err ->
        body.removeView(load)
        if (err != null || arr == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = arr.objs()
        if (items.isEmpty()) { body.addView(ogText("还没有加星标的仓库", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(30), 0, dp(30)) }); return@bg }
        for (r in items) body.addView(ogRepoCard(r, false, g), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    }
}

// ===== 新增官方页面 =====
private fun MainActivity.ogSwitchRow(parent: LinearLayout, title: String, sub: String = "", key: String, def: Boolean = true) {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), dp(12), dp(2), dp(12)) }
    val cc = Ui.vbox(this); cc.addView(ogText(title, 15.5f, pal.text, false))
    if (sub.isNotBlank()) cc.addView(ogText(sub, 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0); it.setLineSpacing(dp(2).toFloat(), 1.12f) })
    row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
    val sw = Switch(this).apply { isChecked = ogPrefBool(key, def); setOnCheckedChangeListener { _, v -> ogPrefSet(key, v) } }
    row.addView(sw); parent.addView(row, LinearLayout.LayoutParams(-1, -2))
}
private fun MainActivity.ogRadioSheet(title: String, options: List<String>, selected: Int, onPick: (Int) -> Unit) {
    val dlg = android.app.Dialog(this); val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(22), dp(12), dp(22), dp(22)); background = GradientDrawable().apply { setColor(pal.card); setCornerRadius(dp(18) * 1f) } }
    val handle = View(this).apply { background = GradientDrawable().apply { setColor(Color.parseColor("#C9CCD1")); cornerRadius = dp(2) * 1f } }
    box.addView(handle, LinearLayout.LayoutParams(dp(42), dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(16) })
    val th = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, 0, 0, dp(10)) }
    th.addView(ogText("✕", 18f, pal.text, false).also { it.setPadding(0, dp(4), dp(16), dp(4)); it.setOnClickListener { dlg.dismiss() } })
    th.addView(ogText(title, 18f, pal.text, true)); box.addView(th)
    for ((i, opt) in options.withIndex()) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { dlg.dismiss(); onPick(i) } }
        row.addView(ogText(opt, 15.5f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(ogText(if (i == selected) "◉" else "○", 20f, if (i == selected) pal.accent else pal.fgMuted(), false)); box.addView(row)
    }
    dlg.setContentView(box); dlg.window?.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT)); dlg.window?.setGravity(Gravity.BOTTOM); dlg.window?.setLayout(-1, -2); dlg.show()
}
fun MainActivity.ogLanguageSheet() {
    val opts = listOf("跟随系统", "English", "Español", "Português (Brasil)", "日本語", "简体中文", "繁體中文", "Deutsch", "한국어")
    val keys = listOf("", "en", "es", "pt", "ja", "zh", "tw", "de", "ko")
    val cur = keys.indexOf(ksStr("lang", "zh")).coerceAtLeast(0)
    ogRadioSheet("语言", opts, cur) { w -> if (keys[w] == "tw") ksSetStr("lang", "tw") else ksSetStr("lang", if (keys[w] == "zh" || keys[w].isBlank()) "zh" else "en"); toast("语言已更新"); render() }
}
private fun MainActivity.ogPrivacy(body: LinearLayout) {
    body.addView(ogText("可选活动数据跟踪", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, dp(8)) })
    ogSwitchRow(body, "发送故障报告", key = "privacy_crash", def = true); ogSwitchRow(body, "发送分析", key = "privacy_analytics", def = true)
    body.addView(ogText("${displayName()} 收集故障报告和分析事件，以诊断、分析和修复应用相关问题，并继续改进功能。有关详细信息，请参阅隐私声明。", 13.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(10), 0, dp(16)); it.setLineSpacing(dp(2).toFloat(), 1.2f) })
    ogDivider(body)
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(16), 0, dp(16)); setOnClickListener { openBrowser(this@ogPrivacy, "https://docs.github.com/site-policy/privacy-policies/github-privacy-statement") } }
    row.addView(ogText("隐私政策", 16f, pal.text, false)); body.addView(row)
}
private fun MainActivity.displayName(): String = "码仓"
private fun MainActivity.ogCopilot(body: LinearLayout) {
    val login = store.current()?.login ?: "未登录"
    body.addView(ogText("订阅", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, dp(8)) })
    body.addView(ogText("Copilot Free", 26f, pal.text, true)); body.addView(ogText("$login 的激活许可证", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, dp(14)) })
    ogDivider(body); body.addView(ogText("用量", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(8)) })
    for ((t, pct) in listOf("代码补全" to 50, "聊天消息" to 60)) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(14), 0, dp(14)) }
        row.addView(ogText(t, 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("已用 $pct%  ◔", 15f, pal.text, false)); body.addView(row)
    }
    val up = ogBtn("升级计划", false) { openBrowser(this, "https://github.com/features/copilot/plans") }
    up.background = GradientDrawable().apply { setColor(Color.parseColor("#DDF4FF")); setCornerRadius(dp(9) * 1f); setStroke(dp(1), Color.parseColor("#54AEFF")) }; up.setTextColor(Color.parseColor("#0969DA")); up.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }; body.addView(up)
    body.addView(ogText("升级 Copilot 计划，获得更高的用量上限、高级模型、AI 审阅功能等。", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(12), 0, dp(14)); it.setLineSpacing(dp(2).toFloat(), 1.18f) })
    ogDivider(body); body.addView(ogText("关于", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(8)) })
    for ((t, u) in listOf("Copilot Free" to "https://github.com/features/copilot", "Copilot" to "https://github.com/features/copilot", "隐私策略" to "https://docs.github.com/site-policy/privacy-policies/github-privacy-statement", "Copilot 条款" to "https://docs.github.com/site-policy/github-terms/github-terms-for-additional-products-and-features")) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(14), 0, dp(14)); setOnClickListener { openBrowser(this@ogCopilot, u) } }
        row.addView(ogText(t, 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 18f, pal.fgMuted(), false)); body.addView(row)
    }
    body.addView(ogText("Copilot Free 和 Pro 可能会显示与公共代码匹配的代码建议，我们可能会使用你的数据来改进产品。你可以随时更改这些设置。", 13f, pal.fgMuted(), false).also { it.setPadding(0, dp(20), 0, dp(10)); it.setLineSpacing(dp(2).toFloat(), 1.18f) })
}
private fun MainActivity.ogAppLock(body: LinearLayout) {
    ogSwitchRow(body, "使用设备凭据解锁应用", key = "app_lock", def = false)
    ogDivider(body)
    body.addView(ogText("开启后，启动或返回码仓时需要验证设备锁屏凭据（PIN / 图案 / 指纹）。", 13.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(20), 0, 0) })
}
private fun MainActivity.ogAccounts(body: LinearLayout) {
    body.addView(ogText("帐户", 24f, pal.text, true).also { it.setPadding(0, 0, 0, dp(10)) })
    for (a in store.accounts()) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { store.currentLogin = a.login; Api.clearCache(); toast("已切换到 @${a.login}"); render() } }
        row.addView(avatarView(a.login, a.login.take(1), 40, true)); row.addView(Ui.hspace(this, 12))
        val cc = Ui.vbox(this); cc.addView(ogText(a.login, 16f, pal.text, false)); cc.addView(ogText("● 已登录" + if (a.login == store.current()?.login) " · 当前" else "", 12f, pal.fgMuted(), false))
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        if (a.login == store.current()?.login) row.addView(ogText("◉", 20f, pal.accent, true)); body.addView(row); ogDivider(body)
    }
    val add = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(16), 0, dp(16)); setOnClickListener { showLoginDialog { render() } } }
    add.addView(ogText("＋", 20f, pal.accent, true), LinearLayout.LayoutParams(dp(32), -2)); add.addView(ogText("添加帐户", 16f, pal.accent, true)); body.addView(add)
    body.addView(ogText("点按帐户可切换；长按可移除（在“我的”页退出登录）", 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(14), 0, 0) })
}
private fun MainActivity.ogCodeOptions(body: LinearLayout) {
    ogSwitchRow(body, "可滚动文件路径", key = "code_scroll_path", def = true)
    ogSwitchRow(body, "显示行号", key = "code_line_numbers", def = true)
    ogSwitchRow(body, "始终使用深色主题", key = "code_dark", def = false)
    ogSwitchRow(body, "覆盖系统字体大小", key = "code_font_override", def = true)
    val sr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(8)) }
    sr.addView(ogText("A", 13f, pal.text, false)); val sb = SeekBar(this).apply { max = 6; progress = 3; layoutParams = LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(8), 0, dp(8), 0) } }; sr.addView(sb); sr.addView(ogText("A", 20f, pal.text, false)); body.addView(sr)
    ogSwitchRow(body, "换行", key = "code_wrap", def = true)
    ogDivider(body); body.addView(ogText("预览", 16f, pal.text, true).also { it.setPadding(0, dp(16), 0, dp(8)) })
    val pre = ogCard(12)
    pre.addView(ogText("▾  .n/code-scanning/new/README.md", 12.5f, pal.text, false).also { it.typeface = Typeface.MONOSPACE; it.setPadding(0, 0, 0, dp(8)) })
    val code = "1  def fibonacci(n)\n2    # A long comment demonstrating\n3    return n if (0..1).include? n\n4    (fibonacci(n-1) + fibonacci(n-2))\n5  end"
    pre.addView(ogText(code, 13f, Color.parseColor("#CF222E"), false).also { it.typeface = Typeface.MONOSPACE; it.setLineSpacing(dp(2).toFloat(), 1.2f) })
    body.addView(pre)
}
private fun MainActivity.ogNotifications(body: LinearLayout) {
    body.addView(ogText("常规", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, dp(6)) })
    val sys = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(12)); setOnClickListener { toast("系统通知设置") } }
    val sc = Ui.vbox(this); sc.addView(ogText("系统选项", 15.5f, pal.text, false)); sc.addView(ogText("配置此设备的通知", 12.5f, pal.fgMuted(), false))
    sys.addView(sc, LinearLayout.LayoutParams(0, -2, 1f)); sys.addView(ogText("⚙", 20f, pal.fgMuted(), false)); body.addView(sys)
    ogSwitchRow(body, "工作时间", "关", "notif_work", false)
    ogDivider(body); body.addView(ogText("推送通知类型", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(6)) })
    for ((t, k, d) in listOf(Triple("直接提及", "n_mention", true), Triple("已请求审核", "n_review", true), Triple("已分配", "n_assigned", true), Triple("部署审查", "n_deploy", true), Triple("拉取请求审查", "n_pr", true), Triple("工作流运行", "n_workflow", true), Triple("仅失败的工作流", "n_failed", false))) ogSwitchRow(body, t, key = k, def = d)
    ogDivider(body); body.addView(ogText("实时通知", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(6)) })
    ogSwitchRow(body, "云会话更新", "云会话更新需要 Android 16 或更高版本。如果使用较旧版本，仍将收到智能体的进度通知", "n_cloud", true)
    ogSwitchRow(body, "远程会话更新", "远程会话更新需要 Android 16 或更高版本。如果使用较旧版本，仍将收到远程控制会话的进度通知", "n_remote", true)
    ogDivider(body); body.addView(ogText("滑动选项", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(16), 0, dp(6)) })
    for ((t, sub, action) in listOf(Triple("向左滑动", "标记为完成", "标记为完成"), Triple("向右滑动", "取消订阅", "取消订阅"))) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(12), 0, dp(8)) }
        val cc = Ui.vbox(this); cc.addView(ogText(t, 15.5f, pal.text, false)); cc.addView(ogText(sub, 12.5f, pal.fgMuted(), false)); row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(ogText("更改", 14f, pal.accent, true).also { it.setOnClickListener { AlertDialog.Builder(this).setTitle(t).setItems(arrayOf("标记为完成", "取消订阅", "不操作")) { _, _ -> toast("已更新：$action") }.show() } }); body.addView(row)
    }
}
private fun MainActivity.ogWorkEdit(body: LinearLayout) {
    val all = listOf("issues" to Triple("◎", 0xFF2DA44E.toInt(), "议题"), "pulls" to Triple("⑂", 0xFF1F883D.toInt(), "拉取请求"), "discussions" to Triple("▣", 0xFF8250DF.toInt(), "讨论"), "projects" to Triple("▦", 0xFF57606A.toInt(), "项目"), "repos" to Triple("▤", 0xFF57606A.toInt(), "排名靠前的存储库"), "orgs" to Triple("▥", 0xFFD29922.toInt(), "组织"), "starred" to Triple("★", 0xFFD4A72C.toInt(), "已加星标"))
    val enabled = ogPrefStr("work_enabled", "issues,pulls,discussions,projects,repos,orgs,starred").split(",").toMutableSet()
    body.addView(ogText("编辑我的工作", 24f, pal.text, true).also { it.setPadding(0, 0, 0, dp(10)) })
    for ((key, info) in all) {
        val (icon, color, title) = info
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, dp(10)) }
        val cb = CheckBox(this).apply { isChecked = key in enabled; setOnCheckedChangeListener { _, v -> if (v) enabled.add(key) else enabled.remove(key) } }
        row.addView(cb, LinearLayout.LayoutParams(dp(36), dp(36)))
        val ic = ogText(icon, 17f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(color); cornerRadius = dp(8) * 1f } }
        row.addView(ic, LinearLayout.LayoutParams(dp(38), dp(38)).apply { marginEnd = dp(14) })
        row.addView(ogText(title, 16f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("⠿", 18f, pal.fgMuted(), false)); body.addView(row)
    }
    val save = ogBtn("保存", true) { ogPrefSetStr("work_enabled", enabled.joinToString(",")); toast("已保存"); pop() }; save.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(20) }; body.addView(save)
}
private var ogIssueScope = "involves:@me"
private var ogIssueState = "open"
private var ogIssueSort = "updated"
private fun MainActivity.ogIssueSearch(body: LinearLayout, pull: Boolean) {
    if (store.token().isBlank()) { body.addView(loginPromptView("登录后查看${if (pull) "拉取请求" else "议题"}")); return }
    val typeWord = if (pull) "拉取请求" else "议题"
    // 搜索栏
    val search = TextView(this).apply {
        text = "⌕  搜索${typeWord}"; textSize = 14f; setTextColor(pal.fgMuted()); setPadding(dp(14), dp(10), dp(14), dp(10))
        background = GradientDrawable().apply { setColor(pal.card); setCornerRadius(dp(10) * 1f); setStroke(dp(1), pal.border) }
        setOnClickListener { push(Scr.Search) }
    }
    body.addView(search, LinearLayout.LayoutParams(-1, -2))
    // 范围与状态筛选行
    val chips = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, dp(2)) }
    val scopeLabel = when (ogIssueScope) { "assignee:@me" -> "已分配给你"; "mentions:@me" -> "提及你"; "author:@me" -> "创建者"; "involves:@me" -> "参与"; else -> "全部" }
    val stateLabel = when (ogIssueState) { "closed" -> "已关闭"; "all" -> "全部状态"; else -> "打开" }
    val sortLabel = when (ogIssueSort) { "created" -> "最新创建"; "comments" -> "评论最多"; else -> "最近更新" }
    chips.addView(ogChip(scopeLabel) {
        ogRadioSheet("筛选范围", listOf("参与", "已分配给你", "提及你", "创建者"), listOf("involves:@me", "assignee:@me", "mentions:@me", "author:@me").indexOf(ogIssueScope).coerceAtLeast(0)) { idx ->
            ogIssueScope = listOf("involves:@me", "assignee:@me", "mentions:@me", "author:@me")[idx]; render()
        }
    })
    chips.addView(Ui.hspace(this, 8))
    chips.addView(ogChip(stateLabel) {
        ogRadioSheet("状态", listOf("打开", "已关闭", "全部状态"), listOf("open", "closed", "all").indexOf(ogIssueState).coerceAtLeast(0)) { idx ->
            ogIssueState = listOf("open", "closed", "all")[idx]; render()
        }
    })
    chips.addView(Ui.hspace(this, 8))
    chips.addView(ogChip(sortLabel) {
        ogRadioSheet("排序方式", listOf("最近更新", "最新创建", "评论最多"), listOf("updated", "created", "comments").indexOf(ogIssueSort).coerceAtLeast(0)) { idx ->
            ogIssueSort = listOf("updated", "created", "comments")[idx]; render()
        }
    })
    body.addView(chips)
    val load = loadingView("正在加载…"); body.addView(load)
    val q = "is:${if (pull) "pr" else "issue"} ${ogIssueScope}" + if (ogIssueState != "all") " state:$ogIssueState" else ""
    bg({ Api.obj(this, "/search/issues?q=${Net.urlEnc(q)}&sort=$ogIssueSort&order=desc&per_page=20") }) { obj, err ->
        body.removeView(load)
        if (err != null || obj == null) { body.addView(errorView(err ?: "加载失败") { render() }); return@bg }
        val items = obj.ar("items")?.objs() ?: emptyList()
        body.addView(ogText("${obj.lg("total_count")} 个结果", 12.5f, pal.fgMuted(), false).also { it.setPadding(dp(2), dp(12), 0, dp(4)) })
        if (items.isEmpty()) { body.addView(emptyView("暂无$typeWord", "换个筛选条件试试")); return@bg }
        for (item in items.take(20)) {
            val c = ogCard(0)
            val cc = Ui.vbox(this)
            val repo = item.s("repository_url").substringAfter("/repos/", "")
            val num = item.lg("number").toInt()
            val isPull = pull || item.has("pull_request") || item.s("html_url").contains("/pull/")
            val login = item.ob("user")?.s("login").orEmpty()
            val row0 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
            val st = if (item.s("state") == "open") "◉" else "✓"
            val stColor = if (item.s("state") == "open") Color.parseColor("#1F883D") else Color.parseColor("#8250DF")
            row0.addView(ogText(st, 15f, stColor, true).also { it.setPadding(0, 0, dp(8), 0) })
            row0.addView(avatarView(login.ifBlank { "ghost" }, login.take(1).ifBlank { "?" }, 22, false))
            row0.addView(ogText(" $repo  #$num", 13f, pal.fgMuted(), false), LinearLayout.LayoutParams(0, -2, 1f))
            row0.addView(ogText(U.fmtAgo(item.s("updated_at")), 12f, pal.fgMuted(), false))
            cc.addView(row0)
            cc.addView(ogText(item.s("title"), 16f, pal.text, true).also { it.setPadding(0, dp(8), 0, dp(6)); it.setLineSpacing(dp(1).toFloat(), 1.12f) })
            val labels = item.ar("labels")?.objs() ?: emptyList()
            if (labels.isNotEmpty()) {
                val lr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(4)) }
                var count = 0
                for (lb in labels) { if (count >= 3) break; val chip = ogText(lb.s("name"), 11.5f, pal.text, false).apply { setPadding(dp(8), dp(3), dp(8), dp(3)); background = GradientDrawable().apply { setColor(pal.bg); setCornerRadius(dp(9) * 1f); setStroke(dp(1), pal.border) } }; lr.addView(chip); lr.addView(Ui.hspace(this, 6)); count++ }
                cc.addView(lr)
            }
            val info = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(4), 0, 0) }
            info.addView(ogText("🗨 ${item.lg("comments")}", 12.5f, pal.fgMuted(), false))
            item.ob("assignee")?.s("login")?.takeIf { it.isNotBlank() }?.let { info.addView(ogText("  ·  指派给 $it", 12.5f, pal.fgMuted(), false)) }
            cc.addView(info)
            val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(12), dp(14), dp(12)); setOnClickListener { if (repo.isNotBlank()) push(Scr.Issue(repo, num, isPull)) } }
            wrap.addView(cc); c.addView(wrap)
            body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) })
        }
    }
}

// ===== Inbox 多选通知（支持删除） =====
private val ogSelNotifs = mutableSetOf<String>()
private var ogInboxCache: List<JSONObject>? = null
private var ogInboxSelecting = false

fun MainActivity.officialInboxTab(col: LinearLayout, g: Int) {
    if (store.token().isBlank()) { loginPrompt(col, "登录后查看 Inbox 通知"); return }
    val selecting = ogInboxSelecting || ogSelNotifs.isNotEmpty()
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(10)) }
    if (selecting) {
        val close = ogText("✕", 22f, pal.text, false).apply { setPadding(dp(6), dp(2), dp(10), dp(2)); setOnClickListener { ogSelNotifs.clear(); ogInboxSelecting = false; render() } }
        head.addView(close)
        head.addView(ogText("${ogSelNotifs.size} 个已选择", 21f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
        val mark = ogText("○", 21f, pal.fgMuted(), false).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { markSelectedRead() } }
        head.addView(mark)
        val del = ogText("🗑", 19f, pal.red, true).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { deleteSelectedNotifs() } }
        head.addView(del)
        val more = ogText("⋮", 22f, pal.text, true).apply { setPadding(dp(8), dp(2), dp(4), dp(2)); setOnClickListener { showInboxMenu(it) } }
        head.addView(more)
    } else {
        head.addView(ogText("Inbox", 27f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
        val sel = ogText("☰", 20f, pal.accent, true).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { ogInboxSelecting = true; render() } }
        head.addView(sel)
        val filter = ogText("▽", 19f, pal.accent, true).apply { setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { showInboxFilter() } }
        head.addView(filter)
        val rf = ogText("↻", 21f, pal.accent, true).apply { setPadding(dp(8), dp(2), dp(4), dp(2)); setOnClickListener { ogInboxCache = null; Api.clearCache(); render() } }
        head.addView(rf)
    }
    col.addView(head)
    val cached = ogInboxCache
    if (cached != null) {
        renderInboxList(col, cached)
        return
    }
    val load = loadingView("正在加载 Inbox 通知…"); col.addView(load)
    bg({ Api.arr(this, "/notifications?all=true&per_page=30").objs() }) { list, err ->
        col.removeView(load)
        if (err != null || list == null) {
            val msg = err ?: "加载失败"
            if (msg.contains("403") || msg.contains("Resource not accessible", true)) {
                val c = ogCard(14)
                c.addView(ogText("没有读取通知的权限（403）", 16f, pal.red, true))
                c.addView(ogText("当前 GitHub 令牌缺少 Notifications 权限。请在 GitHub 令牌设置中为 fine-grained token 开启 Notifications: Read-only，或为 classic token 勾选 notifications / repo 权限后重新登录。", 13.5f, pal.text, false).also { it.setPadding(0, dp(8), 0, dp(12)); it.setLineSpacing(dp(2).toFloat(), 1.15f) })
                val b1 = ogBtn("打开令牌设置", true) { openBrowser(this, "https://github.com/settings/tokens") }
                b1.layoutParams = LinearLayout.LayoutParams(-1, -2); c.addView(b1)
                val b2 = ogBtn("重试") { ogInboxCache = null; Api.clearCache(); render() }
                b2.layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }; c.addView(b2)
                col.addView(c, LinearLayout.LayoutParams(-1, -2))
            } else col.addView(errorView(msg) { ogInboxCache = null; render() })
            return@bg
        }
        ogInboxCache = list
        renderInboxList(col, list)
    }
}
private fun MainActivity.renderInboxList(col: LinearLayout, list: List<JSONObject>) {
    if (list.isEmpty()) { col.addView(emptyView("Inbox 已清空", "没有通知了")); return }
    for (n in list) {
        val id = n.s("id"); val unread = n.optBoolean("unread", false)
        val sub = n.ob("subject"); val title = sub?.s("title").orEmpty(); val type = sub?.s("type").orEmpty()
        val repo = n.ob("repository")?.s("full_name").orEmpty()
        val selected = ogSelNotifs.contains(id)
        val cardView = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(12), dp(12), dp(12))
            background = GradientDrawable().apply { setColor(if (selected) Color.parseColor("#DDF1FF") else pal.card); setStroke(dp(1), pal.border) }
        }
        // 左侧选择圈
        val check = ogText(if (selected) "◉" else "○", 22f, if (selected) pal.accent else pal.fgMuted(), false).apply {
            setPadding(dp(4), dp(8), dp(10), dp(8))
            setOnClickListener { if (selected) ogSelNotifs.remove(id) else ogSelNotifs.add(id); ogInboxSelecting = true; render() }
        }
        cardView.addView(check)
        val badge = ogText(if (type == "CheckSuite" || n.s("reason") == "ci_activity" || title.contains("failed", true)) "✕" else "●", 14f, Color.WHITE, true).apply {
            gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(if (type == "CheckSuite" || title.contains("failed", true)) Color.parseColor("#DA3633") else Color.parseColor("#1F883D")); setShape(GradientDrawable.OVAL) }
        }
        cardView.addView(badge, LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginEnd = dp(10) })
        val cc = Ui.vbox(this)
        val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        top.addView(ogText(repo.ifBlank { "GitHub" }, 12.5f, pal.fgMuted(), false), LinearLayout.LayoutParams(0, -2, 1f))
        top.addView(ogText(U.fmtAgo(n.s("updated_at")), 12f, pal.fgMuted(), false)); cc.addView(top)
        if (unread) cc.addView(ogText("●", 9f, pal.accent, false).also { it.setPadding(0, dp(2), 0, 0) })
        cc.addView(ogText(title.ifBlank { "(无标题)" }, 15.5f, pal.text, true).also { it.setPadding(0, dp(3), 0, dp(4)); it.setLineSpacing(dp(1).toFloat(), 1.12f) })
        val reason = when (n.s("reason")) { "mention" -> "提到了你"; "assign" -> "指派给你"; "review_requested" -> "请求你审查"; "comment" -> "评论"; "subscribed" -> "已订阅"; "state_change" -> "状态变化"; "ci_activity" -> "The run has failed."; else -> n.s("reason") }
        cc.addView(ogText("◉  $reason", 12.5f, pal.fgMuted(), false))
        cardView.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        cardView.setOnClickListener {
            if (ogInboxSelecting || ogSelNotifs.isNotEmpty()) {
                if (selected) ogSelNotifs.remove(id) else ogSelNotifs.add(id); render()
            } else openNotification(n)
        }
        cardView.setOnLongClickListener { ogInboxSelecting = true; ogSelNotifs.add(id); render(); true }
        col.addView(cardView, LinearLayout.LayoutParams(-1, -2))
        val div = View(this); div.setBackgroundColor(pal.border); col.addView(div, LinearLayout.LayoutParams(-1, dp(1)))
    }
}
private fun MainActivity.openNotification(n: JSONObject) {
    val id = n.s("id")
    bg({ try { Api.call(this, "PATCH", "/notifications/threads/$id"); true } catch (_: Exception) { false } }) { _, _ -> }
    val url = n.ob("subject")?.s("url").orEmpty(); val after = url.substringAfter("/repos/", ""); val parts = after.split("/")
    if (parts.size >= 4) {
        val full = parts[0] + "/" + parts[1]
        when (parts[2]) { "pulls" -> push(Scr.Issue(full, parts[3].toIntOrNull() ?: 0, true)); "issues" -> push(Scr.Issue(full, parts[3].toIntOrNull() ?: 0, false)); "commits" -> push(Scr.Commit(full, parts[3])); else -> openRepo(full) }
    } else { val repo = n.ob("repository")?.s("full_name").orEmpty(); if (repo.isNotBlank()) openRepo(repo) }
}
private fun MainActivity.showInboxMenu(anchor: View) {
    val pm = android.widget.PopupMenu(this, anchor)
    pm.menu.add(0, 0, 0, "全选"); pm.menu.add(0, 1, 1, "取消全选"); pm.menu.add(0, 2, 2, "删除所选")
    pm.setOnMenuItemClickListener {
        when (it.itemId) {
            0 -> { ogInboxCache?.forEach { n -> ogSelNotifs.add(n.s("id")) }; render() }
            1 -> { ogSelNotifs.clear(); ogInboxSelecting = false; render() }
            else -> deleteSelectedNotifs()
        }
        true
    }
    pm.show()
}
private fun MainActivity.showInboxFilter() {
    AlertDialog.Builder(this).setTitle("筛选 Inbox").setItems(arrayOf("全部通知", "仅未读", "仅失败的工作流", "仅提及我的")) { _, w ->
        val base = ogInboxCache ?: return@setItems
        val filtered = when (w) { 1 -> base.filter { it.optBoolean("unread", false) }; 2 -> base.filter { it.ob("subject")?.s("title")?.contains("failed", true) == true }; 3 -> base.filter { it.s("reason") == "mention" }; else -> base }
        ogInboxCache = filtered; render()
    }.show()
}
private fun MainActivity.markSelectedRead() {
    val ids = ogSelNotifs.toList(); if (ids.isEmpty()) { toast("请先选择通知"); return }
    bg({
        for (id in ids) { try { Api.call(this, "PATCH", "/notifications/threads/$id"); true } catch (_: Exception) { false } }
        true
    }) { _, err -> toast(if (err == null) "已标记 ${ids.size} 条为已读" else "操作失败：$err"); ogInboxCache = null; ogSelNotifs.clear(); ogInboxSelecting = false; render() }
}
private fun MainActivity.deleteSelectedNotifs() {
    val ids = ogSelNotifs.toList(); if (ids.isEmpty()) { toast("请先选择要删除的通知"); return }
    AlertDialog.Builder(this).setTitle("删除通知").setMessage("确定删除所选的 ${ids.size} 条通知吗？将从 Inbox 中移除（GitHub 会标记该线程为完成）。").setPositiveButton("删除") { _, _ ->
        bg({
            var ok = 0
            for (id in ids) { try { Api.call(this, "DELETE", "/notifications/threads/$id"); ok++ } catch (_: Exception) {} }
            ok
        }) { ok, err ->
            if (err != null) toast("删除失败：$err") else {
                val removed = ogInboxCache?.filterNot { it.s("id") in ids } ?: emptyList()
                ogInboxCache = removed; ogSelNotifs.clear(); ogInboxSelecting = false
                toast("已删除 ${ids.size} 条通知"); render()
            }
        }
    }.setNegativeButton("取消", null).show()
}

// ===== Copilot 官方风格首页 / 筛选器 / 环境 / 新会话 =====
fun MainActivity.ogCopilotHome(s: Scr.Agents, g: Int): View {
    val holder = FrameLayout(this).apply { setBackgroundColor(pal.bg) }
    val sc = ScrollView(this); val col = Ui.vbox(this, 16, 8); sc.addView(col); holder.addView(sc, FrameLayout.LayoutParams(-1, -1))
    val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    head.addView(ogText("Copilot", 27f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    head.addView(ogText("▽", 19f, pal.accent, true).apply { setPadding(dp(10), dp(2), dp(10), dp(2)); setOnClickListener { push(Scr.OfficialPage("copilot_filters")) } })
    head.addView(ogText("▤", 19f, pal.accent, false).apply { setPadding(dp(10), dp(2), dp(4), dp(2)); setOnClickListener { v -> val pm = android.widget.PopupMenu(this@ogCopilotHome, v); pm.menu.add(0,0,0,"筛选器设置"); pm.menu.add(0,1,1,"Copilot 环境设置"); pm.setOnMenuItemClickListener { if (it.itemId == 0) push(Scr.OfficialPage("copilot_filters")) else push(Scr.OfficialPage("copilot_env")); true }; pm.show() } })
    col.addView(head)
    if (ogPrefBool("copilot_banner", true)) {
        val bc = ogCard(14)
        val br = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.TOP }
        br.addView(ogText("☻", 24f, pal.text, false).apply { setPadding(0, 0, dp(10), 0) })
        val bcc = Ui.vbox(this)
        bcc.addView(ogText("认识全新的 Copilot", 17f, pal.text, true))
        bcc.addView(ogText("Copilot 现在提供无缝衔接的连接体验。开启一个会话，无论你接下来在何处工作，都能无缝衔接。", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(8), 0, dp(4)); it.setLineSpacing(dp(2).toFloat(), 1.15f) })
        bcc.addView(ogText("查看新增功能", 14f, pal.accent, true).also { it.setPadding(0, dp(8), 0, 0); it.setOnClickListener { openBrowser(this, "https://github.com/features/copilot") } })
        br.addView(bcc, LinearLayout.LayoutParams(0, -2, 1f))
        br.addView(ogText("✕", 15f, pal.fgMuted(), false).apply { setPadding(dp(6), 2, 0, 6); setOnClickListener { ogPrefSet("copilot_banner", false); render() } })
        bc.addView(br); col.addView(bc)
    }
    col.addView(ogText("最近使用", 14f, pal.fgMuted(), false).also { it.setPadding(dp(2), dp(18), 0, dp(8)) })
    val sessions = loadAgentSessions().sortedByDescending { it.lg("time") }
    if (sessions.isEmpty()) col.addView(ogText("还没有使用记录，点击右下角 + 新建会话", 13.5f, pal.fgMuted(), false).also { it.setPadding(dp(2), dp(8), 0, dp(8)) })
    for (sess in sessions.take(10)) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.TOP; setPadding(dp(2), dp(10), dp(2), dp(12)); setOnClickListener { push(Scr.NewChat(sess.s("repo").ifBlank { s.full }, sess.s("branch").ifBlank { "main" }, sess.lg("time"))) } }
        row.addView(ogText("◷", 20f, pal.fgMuted(), false), LinearLayout.LayoutParams(dp(32), -2))
        val cc = Ui.vbox(this)
        val tr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        tr.addView(ogText(sess.s("repo").ifBlank { s.full }, 12.5f, pal.fgMuted(), false), LinearLayout.LayoutParams(0, -2, 1f))
        tr.addView(ogText(U.fmtAgo(SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US).apply { timeZone = TimeZone.getTimeZone("UTC") }.format(Date(sess.lg("time")))), 12f, pal.fgMuted(), false))
        cc.addView(tr); cc.addView(ogText(sess.s("title"), 16f, pal.text, false).also { it.setPadding(0, dp(4), 0, dp(4)) })
        cc.addView(ogText("已排队   ☁ 云", 12.5f, pal.fgMuted(), false))
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        val tStamp = sess.lg("time")
        val del = ogText("🗑", 17f, pal.red, true).apply {
            setPadding(dp(10), dp(4), dp(6), dp(4))
            setOnClickListener {
                AlertDialog.Builder(this@ogCopilotHome).setTitle("删除会话").setMessage("确定删除「${sess.s("title")}」吗？").setPositiveButton("删除") { _, _ -> deleteAgentSession(tStamp); toast("已删除会话"); render() }.setNegativeButton("取消", null).show()
            }
        }
        row.addView(del)
        col.addView(row)
        val d = View(this); d.setBackgroundColor(pal.border); col.addView(d, LinearLayout.LayoutParams(-1, dp(1)))
    }
    col.addView(ogText("存储库", 14f, pal.fgMuted(), false).also { it.setPadding(dp(2), dp(22), 0, dp(8)) })
    val repos = LinkedHashMap<String, Int>()
    for (sess in sessions) { val r = sess.s("repo").ifBlank { s.full }; repos[r] = (repos[r] ?: 0) + 1 }
    if (repos.isEmpty()) repos[s.full.ifBlank { "mcajun87/linux-native-apps" }] = 0
    for ((repo, cnt) in repos) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), dp(12), dp(2), dp(12)); setOnClickListener { push(Scr.NewChat(repo, "main")) } }
        row.addView(ogText("▤", 19f, pal.fgMuted(), false), LinearLayout.LayoutParams(dp(32), -2))
        val cc = Ui.vbox(this); cc.addView(ogText(repo, 15f, pal.text, false)); cc.addView(ogText("$cnt 个最近的会话", 12.5f, pal.fgMuted(), false).also { it.setPadding(0, dp(3), 0, 0) })
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 20f, pal.fgMuted(), false)); col.addView(row)
    }
    col.addView(Ui.spacer(this, 90))
    val fab = TextView(this).apply { text = "+"; textSize = 27f; setTextColor(Color.WHITE); gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(Color.parseColor("#0969DA")); cornerRadius = dp(14) * 1f }; elevation = dp(4).toFloat(); setOnClickListener { push(Scr.NewChat(s.full.ifBlank { "mcajun87/linux-native-apps" })) } }
    holder.addView(fab, FrameLayout.LayoutParams(dp(56), dp(56)).apply { gravity = Gravity.END or Gravity.BOTTOM; setMargins(dp(16), 0, dp(16), dp(18)) })
    return holder
}
private fun MainActivity.ogCopilotFilters(body: LinearLayout) {
    val state = arrayOf(ogPrefStr("cp_group", "状态"), ogPrefStr("cp_state", "任何"), ogPrefStr("cp_env", "任何"), ogPrefStr("cp_agent", "任何"), ogPrefStr("cp_repo", "任何存储库"), ogPrefStr("cp_scope", "活动"))
    fun pick(title: String, idx: Int, opts: Array<String>, save: (String) -> Unit) {
        AlertDialog.Builder(this).setTitle(title).setItems(opts) { _, w -> save(opts[w]); render() }.show()
    }
    data class RowDef(val label: String, val idx: Int, val opts: Array<String>)
    for (r in listOf(RowDef("分组依据", 0, arrayOf("状态", "存储库", "智能体", "环境")), RowDef("状态", 1, arrayOf("任何", "活跃", "已完成", "失败")), RowDef("环境", 2, arrayOf("任何", "云", "本地")), RowDef("智能体", 3, arrayOf("任何", "Copilot", "自定义")), RowDef("存储库", 4, arrayOf("任何存储库", "mcajun87/linux-native-apps", "mcajun87/MIO-KITCHEN-SOURCE")), RowDef("任务范围", 5, arrayOf("活动", "已归档", "所有")))) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(14), 0, dp(14)); setOnClickListener { pick(r.label, r.idx, r.opts) { v -> ogPrefSetStr(when (r.idx) { 0 -> "cp_group"; 1 -> "cp_state"; 2 -> "cp_env"; 3 -> "cp_agent"; 4 -> "cp_repo"; else -> "cp_scope" }, v) } } }
        val cc = Ui.vbox(this); cc.addView(ogText(r.label, 17f, pal.text, false)); cc.addView(ogText(state[r.idx], 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
        row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 20f, pal.fgMuted(), false)); body.addView(row); ogDivider(body)
    }
    var count = ogPrefStr("cp_count", "3").toIntOrNull() ?: 3
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(18), 0, dp(18)) }
    row.addView(ogText("每个分区的会话数", 17f, pal.text, false), LinearLayout.LayoutParams(0, -2, 1f))
    val minus = ogText("−", 22f, pal.accent, true).apply { setPadding(dp(12), dp(2), dp(12), dp(2)); setOnClickListener { count = (count - 1).coerceAtLeast(1); ogPrefSetStr("cp_count", count.toString()); render() } }
    row.addView(minus); row.addView(ogText(count.toString(), 17f, pal.text, false).also { it.setPadding(dp(10), 0, dp(10), 0) })
    row.addView(ogText("+", 22f, pal.accent, true).apply { setPadding(dp(12), dp(2), dp(12), dp(2)); setOnClickListener { count = (count + 1).coerceAtMost(10); ogPrefSetStr("cp_count", count.toString()); render() } })
    body.addView(row); ogDivider(body)
    val actions = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(20), 0, 0) }
    actions.addView(ogBtn("重置", false) { listOf("cp_group","cp_state","cp_env","cp_agent","cp_repo","cp_scope","cp_count").forEach { getSharedPreferences("og_prefs", Context.MODE_PRIVATE).edit().remove(it).apply() }; render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
    actions.addView(ogBtn("完成", true) { toast("筛选器设置已保存"); pop() }, LinearLayout.LayoutParams(0, -2, 1f)); body.addView(actions)
}
private fun MainActivity.ogCopilotEnv(body: LinearLayout) {
    val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(14), 0, dp(14)); setOnClickListener { ogRadioSheet("消息传递", listOf("立即发送", "队列消息"), if (ogPrefStr("cp_send", "now") == "now") 0 else 1) { w -> ogPrefStr("cp_send", if (w == 0) "now" else "queue") } } }
    val cc = Ui.vbox(this); cc.addView(ogText("消息传递", 17f, pal.text, false)); cc.addView(ogText("中断当前响应并立即发送。", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(4), 0, 0) })
    row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(ogText("›", 20f, pal.fgMuted(), false)); body.addView(row); ogDivider(body)
    body.addView(ogText("可用环境", 17f, pal.text, true).also { it.setPadding(0, dp(18), 0, dp(12)) })
    body.addView(ogText("没有可用的环境", 17f, pal.text, true))
    body.addView(ogText("在计算机上启动 Copilot CLI 后才能在此处使用它。", 14f, pal.fgMuted(), false).also { it.setPadding(0, dp(6), 0, 0) })
}
fun MainActivity.ogNewChatPage(s: Scr.NewChat, g: Int): View {
    val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(pal.bg) }
    val session = if (s.sid > 0L) loadAgentSession(s.sid) else null
    val bar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(10), dp(10), dp(8)) }
    bar.addView(ogText("←", 23f, pal.text, false).apply { setPadding(dp(6), dp(2), dp(10), dp(2)); setOnClickListener { pop() } })
    bar.addView(ogText(if (session == null) "新会话" else (session.s("title").ifBlank { "会话" }).take(18), 21f, pal.text, true), LinearLayout.LayoutParams(0, -2, 1f))
    if (session != null) bar.addView(ogText("🗑", 17f, pal.red, true).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener {
        AlertDialog.Builder(this@ogNewChatPage).setTitle("删除会话").setMessage("确定删除这个会话吗？").setPositiveButton("删除") { _, _ -> deleteAgentSession(s.sid); stack.removeAt(stack.size - 1); render() }.setNegativeButton("取消", null).show()
    } })
    root.addView(bar)
    if (session != null) {
        // ===== 已有会话：消息气泡 + 底部继续输入 =====
        val sc = ScrollView(this).apply { isFillViewport = true; overScrollMode = View.OVER_SCROLL_NEVER; isVerticalScrollBarEnabled = false }
        val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(12)) }
        sc.addView(list); root.addView(sc, LinearLayout.LayoutParams(-1, 0, 1f))
        val info = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), 0, dp(4), dp(10)) }
        info.addView(ogText("▤ ${session.s("repo")}  ·  ${session.s("branch").ifBlank { "main" }}", 12.5f, pal.fgMuted(), false), LinearLayout.LayoutParams(0, -2, 1f))
        info.addView(ogText("本地会话", 11.5f, pal.accent, false).also { it.setPadding(dp(8), dp(3), dp(8), dp(3)); it.background = GradientDrawable().apply { setColor(pal.accentSoft); setCornerRadius(dp(10) * 1f) } }); list.addView(info)
        val msgs = session.optJSONArray("messages") ?: JSONArray()
        if (msgs.length() == 0) list.addView(ogText("还没有消息，在下方输入继续。", 13.5f, pal.fgMuted(), false))
        for (i in 0 until msgs.length()) {
            val m = msgs.optJSONObject(i) ?: continue
            val mine = m.s("role") == "user"
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = if (mine) Gravity.END else Gravity.START; setPadding(dp(2), dp(4), dp(2), dp(4)) }
            if (!mine) {
                val av = ogText("◆", 12f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(pal.accent); setShape(GradientDrawable.OVAL) } }
                row.addView(av, LinearLayout.LayoutParams(dp(24), dp(24)).apply { topMargin = dp(2); marginEnd = dp(8) })
            }
            val bubble = TextView(this).apply {
                text = m.s("text"); textSize = 14.5f; setLineSpacing(dp(2).toFloat(), 1.16f); includeFontPadding = false
                setTextColor(if (mine) Color.WHITE else pal.text); setPadding(dp(13), dp(10), dp(13), dp(10))
                typeface = AppFonts.get(this@ogNewChatPage, false)
                maxWidth = (resources.displayMetrics.widthPixels * 0.74f).toInt()
                background = GradientDrawable().apply { setColor(if (mine) pal.accent else pal.card); cornerRadius = dp(16) * 1f; if (!mine) setStroke(dp(1), pal.border) }
            }
            row.addView(bubble); list.addView(row)
        }
        val comp = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(10), dp(8)); background = GradientDrawable().apply { setColor(pal.card); setCornerRadius(dp(22) * 1f); setStroke(dp(1), pal.border) } }
        val input = EditText(this).apply { hint = "继续询问 Copilot"; textSize = 15.5f; setTextColor(pal.text); setHintTextColor(pal.fgMuted()); background = null; minLines = 2; gravity = Gravity.TOP or Gravity.START; setPadding(0, dp(4), 0, dp(6)) }
        comp.addView(input)
        val send = ogText("➤", 17f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = GradientDrawable().apply { setColor(pal.accent); setShape(GradientDrawable.OVAL) }; setOnClickListener {
            val v = input.text.toString().trim(); if (v.isEmpty()) { toast("请输入内容"); return@setOnClickListener }
            appendAgentMessage(s.sid, "user", v)
            appendAgentMessage(s.sid, "assistant", "已收到：「${v.take(80)}」。当前版本仍为本地记录模式，远程 Copilot 推理尚未接入。")
            render()
        } }
        comp.addView(send, LinearLayout.LayoutParams(dp(40), dp(40)).apply { gravity = Gravity.END }); root.addView(comp, LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(10), 0, dp(10), dp(10)) })
        sc.post { sc.fullScroll(ScrollView.FOCUS_DOWN) }
        return root
    }
    // ===== 新会话输入页 =====
    val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.BOTTOM; setPadding(dp(14), dp(10), dp(14), dp(14)) }
    root.addView(body, LinearLayout.LayoutParams(-1, 0, 1f))
    val chips = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(0, 0, 0, dp(12)) }
    val owner = store.current()?.login ?: "mcajun87"
    for ((t, kind) in listOf("💬 聊天 ⌄" to "chat", "☁ ${ogPrefStr("cp_env_pick", "云")} ⌄" to "cloud", "▦ $owner ⌄" to "repo")) {
        val chip = ogText(t, 13f, pal.text, false).apply { setPadding(dp(14), dp(8), dp(14), dp(8)); background = GradientDrawable().apply { setColor(pal.card); cornerRadius = dp(18) * 1f; setStroke(dp(1), pal.border) }; setOnClickListener { if (kind == "cloud") ogRadioSheet("运行环境", listOf("云", "本地"), 0) { w -> ogPrefStr("cp_env_pick", if (w == 0) "云" else "本地"); render() } else toast(t) } }
        chips.addView(chip, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(6) })
    }
    body.addView(chips)
    val comp = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(12), dp(12), dp(10)); background = GradientDrawable().apply { setColor(pal.card); cornerRadius = dp(22) * 1f; setStroke(dp(1), pal.border) } }
    val input = EditText(this).apply { hint = "询问任何信息"; textSize = 16f; setTextColor(pal.text); setHintTextColor(pal.fgMuted()); background = null; minLines = 3; gravity = Gravity.TOP or Gravity.START; setPadding(0, dp(4), 0, dp(8)) }
    comp.addView(input)
    val ctr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    ctr.addView(ogText("＋", 22f, pal.text, false).apply { setPadding(dp(4), dp(4), dp(10), dp(4)); setOnClickListener { toast("添加附件") } })
    ctr.addView(ogText("◯ 交互式 ⌄", 13f, pal.text, false).apply { setPadding(dp(10), dp(7), dp(10), dp(7)); background = GradientDrawable().apply { setColor(pal.card2); setCornerRadius(dp(16) * 1f) }; setOnClickListener { ogRadioSheet("消息传递", listOf("立即发送", "队列消息"), if (ogPrefStr("cp_send", "now") == "now") 0 else 1) { w -> ogPrefStr("cp_send", if (w == 0) "now" else "queue") } } })
    ctr.addView(Ui.hspace(this, 6))
    ctr.addView(ogText("Copilot Fusion", 13f, pal.text, false).apply { setPadding(dp(10), dp(7), dp(10), dp(7)); background = GradientDrawable().apply { setColor(pal.card2); setCornerRadius(dp(16) * 1f) }; setOnClickListener { toast("Copilot Fusion") } })
    ctr.addView(LinearLayout(this).also { it.layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
    val mic = TextView(this).apply { text = "➤"; textSize = 17f; gravity = Gravity.CENTER; setTextColor(Color.WHITE); background = GradientDrawable().apply { setColor(pal.accent); setShape(GradientDrawable.OVAL) } }
    mic.setOnClickListener {
        val v = input.text.toString().trim(); if (v.isEmpty()) { toast("请输入内容"); return@setOnClickListener }
        val t = saveAgentSession(v.take(24), s.full, s.branch ?: "main")
        if (stack.isNotEmpty()) stack[stack.size - 1] = Scr.NewChat(s.full, s.branch ?: "main", t)
        toast("已创建会话"); render()
    }
    ctr.addView(mic, LinearLayout.LayoutParams(dp(42), dp(42))); comp.addView(ctr); body.addView(comp)
    return root
}
