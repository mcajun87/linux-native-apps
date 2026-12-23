package com.macang.client

import android.app.Activity
import android.app.AlertDialog
import android.app.ProgressDialog
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import org.json.JSONObject

sealed class Scr {
    data class Root(val tab: Int) : Scr()
    data class Repo(val full: String, var tab: String = "overview", var branch: String? = null, var dir: String = "", var issueState: String = "open", var pullState: String = "open", var starred: Int? = null) : Scr()
    data class Files(val full: String, var branch: String? = null, var dir: String = "") : Scr()
    data class Contributors(val full: String) : Scr()
    data class Watchers(val full: String) : Scr()
    data class License(val full: String) : Scr()
    data class Commits(val full: String, var branch: String? = null) : Scr()
    data class Issues(val full: String, val isPull: Boolean) : Scr()
    data class Workflows(val full: String) : Scr()
    data class Workflow(val full: String, val id: Long, val name: String, val path: String) : Scr()
    data class WorkflowRun(val full: String, val workflowName: String, val runId: Long) : Scr()
    data class WorkflowJob(val full: String, val workflowName: String, val runId: Long, val jobId: Long, val jobName: String) : Scr()
    data class Releases(val full: String) : Scr()
    data class Release(val full: String, val tag: String, val name: String, val isLatest: Boolean = false) : Scr()
    data class KomiPage(val kind: String) : Scr()
    data class OfficialPage(val kind: String) : Scr()
    data class Agents(val full: String) : Scr()
    data class NewChat(val full: String, var branch: String? = null, val sid: Long = 0L) : Scr()
    data class Blob(val full: String, val path: String, val ref: String) : Scr()
    data class Commit(val full: String, val sha: String) : Scr()
    data class Issue(val full: String, val num: Int, val isPull: Boolean) : Scr()
    data class User(val login: String) : Scr()
    object Search : Scr()
    object Notifs : Scr()
    object Gists : Scr()
    data class StoreApp(val full: String) : Scr()
}

class MainActivity : Activity() {
    lateinit var store: Store
    lateinit var pal: Palette
    lateinit var topbar: LinearLayout
    lateinit var content: FrameLayout
    lateinit var bottomnav: LinearLayout
    val stack = ArrayList<Scr>()
    var gen = 0
    var repoFilter = "all"
    var repoSort = "updated"
    var hotTab = 0
    var searchQuery = ""
    var searchType = "repositories"

    val TABS = arrayOf("主页", "Inbox", "探索", "商店", "我的")
    val TAB_ICONS = arrayOf("book", "chart", "flame", "grid", "user")
    var storeKind = 0
    var storeQuery = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = Store(this)
        pal = palette(store.isDark(), if (store.dynamicColor) dynamicSeed(this) else null)
        applySystemBars()
        val rootLayout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(pal.bg)
            fitsSystemWindows = true
        }
        topbar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16), dp(12), dp(16), dp(8))
            setBackgroundColor(pal.bg)
        }
        content = FrameLayout(this)
        rootLayout.addView(topbar, LinearLayout.LayoutParams(-1, -2))
        rootLayout.addView(content, LinearLayout.LayoutParams(-1, 0, 1f))
        bottomnav = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12), dp(8), dp(12), dp(10))
            setBackgroundColor(pal.sidebar)
            elevation = dp(3).toFloat()
        }
        rootLayout.addView(bottomnav, LinearLayout.LayoutParams(-1, -2))
        setContentView(rootLayout)
        stack.add(Scr.Root(0))
        render()
    }

    override fun onBackPressed() {
        if (stack.size > 1) {
            stack.removeAt(stack.size - 1)
            render()
        } else if ((stack.lastOrNull() as? Scr.Root)?.tab != 0) {
            stack.clear(); stack.add(Scr.Root(0)); render()
        } else super.onBackPressed()
    }

    fun toast(msg: String) = Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()

    private var lastNavKey = ""
    private var lastNavAt = 0L
    private fun navAllowed(key: String): Boolean {
        val now = android.os.SystemClock.uptimeMillis()
        if (key == lastNavKey && now - lastNavAt < 260L) return false
        lastNavKey = key; lastNavAt = now; return true
    }
    fun push(s: Scr) { if (!navAllowed(s.toString())) return; stack.add(s); render() }

    fun pop() { if (!navAllowed("pop")) return; if (stack.size > 1) { stack.removeAt(stack.size - 1); render() } }

    fun openRoot(tab: Int) { if (!navAllowed("root:$tab")) return; stack.clear(); stack.add(Scr.Root(tab)); render() }

    fun toggleTheme() {
        val dark = !store.isDark()
        store.theme = if (dark) "dark" else "light"
        recreate()
    }

    fun refreshAll() { Api.clearCache(); render(); toast("已刷新") }

    fun applySystemBars() {
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.sidebar
        var flags = window.decorView.systemUiVisibility
        flags = if (!pal.dark) flags or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR else flags and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            flags = if (!pal.dark) flags or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR else flags and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv()
        }
        window.decorView.systemUiVisibility = flags
    }

    fun render() {
        gen++
        pal = palette(store.isDark(), if (store.dynamicColor) dynamicSeed(this) else null)
        applySystemBars()
        buildTopbar()
        buildBottomnav()
        content.removeAllViews()
        if (isFinishing || isDestroyed) return
        val g = gen
        val view = when (val s = stack.last()) {
            is Scr.Root -> rootView(s, g)
            is Scr.Repo -> repoView(s, g)
            is Scr.Files -> filesView(s, g)
            is Scr.Contributors -> contributorsView(s, g)
            is Scr.Watchers -> watchersView(s, g)
            is Scr.License -> licenseView(s, g)
            is Scr.Commits -> commitsView(s, g)
            is Scr.Issues -> issuesScreen(s, g)
            is Scr.Workflows -> workflowsView(s, g)
            is Scr.Workflow -> workflowDetailView(s, g)
            is Scr.WorkflowRun -> workflowRunView(s, g)
            is Scr.WorkflowJob -> workflowJobView(s, g)
            is Scr.Releases -> releasesListView(s, g)
            is Scr.Release -> releaseDetailView(s, g)
            is Scr.KomiPage -> komiPageView(s, g)
            is Scr.OfficialPage -> officialPageView(s, g)
            is Scr.Agents -> ogCopilotHome(s, g)
            is Scr.NewChat -> ogNewChatPage(s, g)
            is Scr.Blob -> blobView(s, g)
            is Scr.Commit -> commitView(s, g)
            is Scr.Issue -> issueView(s, g)
            is Scr.User -> userView(s, g)
            Scr.Search -> searchView(g)
            Scr.Notifs -> notifsView(g)
            Scr.Gists -> gistsView(g)
            is Scr.StoreApp -> storeAppView(s, g)
        }
        content.addView(view, FrameLayout.LayoutParams(-1, -1))
    }

    fun screenTitle(): String = when (val s = stack.last()) {
        is Scr.Root -> "码仓"
        is Scr.Repo -> s.full
        is Scr.Files -> "文件"
        is Scr.Contributors -> "贡献者"
        is Scr.Watchers -> "关注者"
        is Scr.License -> "许可"
        is Scr.Commits -> "提交"
        is Scr.Issues -> if (s.isPull) "拉取请求" else "议题"
        is Scr.Workflows -> "工作流"
        is Scr.Workflow -> s.name
        is Scr.WorkflowRun -> s.workflowName
        is Scr.WorkflowJob -> "${s.workflowName} / ${s.jobName}"
        is Scr.Releases -> "发行版"
        is Scr.Release -> s.name.ifBlank { s.tag }
        is Scr.KomiPage -> s.kind
        is Scr.OfficialPage -> s.kind
        is Scr.Agents -> "智能体会话"
        is Scr.NewChat -> "新会话"
        is Scr.Blob -> s.path.substringAfterLast('/')
        is Scr.Commit -> "提交 ${s.sha.take(7)}"
        is Scr.Issue -> if (s.isPull) "合并 #${s.num}" else "问题 #${s.num}"
        is Scr.User -> s.login
        Scr.Search -> "搜索"
        Scr.Notifs -> "通知"
        Scr.Gists -> "代码片段"
        is Scr.StoreApp -> s.full
    }

    fun buildTopbar() {
        topbar.removeAllViews()
        topbar.setBackgroundColor(pal.bg)
        topbar.visibility = View.VISIBLE
        val curScreen = stack.lastOrNull()
        if ((curScreen is Scr.Root && (curScreen.tab == 0 || curScreen.tab == 1 || curScreen.tab == 2 || curScreen.tab == 3)) || curScreen is Scr.KomiPage || curScreen is Scr.OfficialPage) {
            topbar.visibility = View.GONE
            return
        }
        if (curScreen is Scr.Workflows || curScreen is Scr.Workflow || curScreen is Scr.WorkflowRun || curScreen is Scr.WorkflowJob || curScreen is Scr.Releases || curScreen is Scr.Release) {
            buildWorkflowTopbar(curScreen)
            return
        }
        if (stack.size > 1) {
            val back = IconView(this, "back", pal.text, 22f)
            back.background = Ui.rounded(this, pal.card, 18f, pal.border, 1f)
            back.setPadding(dp(7), dp(7), dp(7), dp(7))
            back.layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
            back.setOnClickListener { pop() }
            topbar.addView(back)
            topbar.addView(Ui.hspace(this, 10))
        }
        val logo = TextView(this).apply {
            text = "码"
            setTextColor(Color.WHITE)
            textSize = 17f
            typeface = AppFonts.get(this@MainActivity, true)
            gravity = Gravity.CENTER
            includeFontPadding = false
            background = Ui.rounded(this@MainActivity, pal.accent, 12f)
            layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
        }
        topbar.addView(logo)
        topbar.addView(Ui.hspace(this, 8))
        val title = Ui.label(this, screenTitle(), 20f, pal.text, true)
        title.maxLines = 1
        title.ellipsize = android.text.TextUtils.TruncateAt.END
        title.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
        topbar.addView(title)
        if (stack.last() !is Scr.Search) {
            val search = IconView(this, "search", pal.text, 23f)
            search.setOnClickListener { push(Scr.Search) }
            topbar.addView(search)
            topbar.addView(Ui.hspace(this, 12))
        }
        val theme = Ui.button(this, if (store.isDark()) "浅色" else "深色", 12f, pal.text, pal.card, 18f, 13, 7, false, pal.border)
        theme.setOnClickListener { toggleTheme() }
        topbar.addView(theme)
    }

    fun buildWorkflowTopbar(s: Scr) {
        val back = IconView(this, "back", pal.text, 24f)
        back.layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
        back.setOnClickListener { pop() }
        topbar.addView(back)
        topbar.addView(Ui.hspace(this, 8))
        if (s is Scr.Releases) {
            val tv = Ui.vbox(this, 0, 0)
            tv.addView(Ui.label(this, s.full, 12.5f, pal.fgMuted(), false))
            tv.addView(Ui.label(this, "发行版", 21f, pal.text, true).also { it.setPadding(0, dp(2), 0, 0) })
            topbar.addView(tv, LinearLayout.LayoutParams(0, -2, 1f))
            return
        }
        if (s is Scr.Release) {
            topbar.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
            val share = IconView(this, "share", ghBlue(), 23f)
            share.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
            share.setPadding(dp(7), dp(7), dp(7), dp(7))
            share.setOnClickListener {
                shareText("${s.name.ifBlank { s.tag }}\nhttps://github.com/${s.full}/releases/tag/${s.tag}")
            }
            topbar.addView(share)
            return
        }
        val titleText = when (s) {
            is Scr.Workflows -> "工作流"
            is Scr.Workflow -> s.name
            is Scr.WorkflowJob -> "${s.workflowName} / ${s.jobName}"
        is Scr.Releases -> "发行版"
        is Scr.Release -> s.name.ifBlank { s.tag }
        is Scr.KomiPage -> s.kind
        is Scr.OfficialPage -> s.kind
            else -> ""
        }
        val title = Ui.label(this, titleText, 21f, pal.text, true)
        title.maxLines = 1
        title.ellipsize = android.text.TextUtils.TruncateAt.END
        topbar.addView(title, LinearLayout.LayoutParams(0, -2, 1f))
        val url = when (s) {
            is Scr.Workflows -> "https://github.com/${s.full}/actions"
            is Scr.Workflow -> "https://github.com/${s.full}/actions/workflows/${s.path.substringAfterLast('/')}"
            is Scr.WorkflowRun -> "https://github.com/${s.full}/actions/runs/${s.runId}"
            is Scr.WorkflowJob -> "https://github.com/${s.full}/actions/runs/${s.runId}"
            else -> ""
        }
        val full = when (s) {
            is Scr.Workflows -> s.full
            is Scr.Workflow -> s.full
            is Scr.WorkflowRun -> s.full
            is Scr.WorkflowJob -> s.full
            else -> ""
        }
        val share = IconView(this, "share", ghBlue(), 23f)
        share.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
        share.setPadding(dp(7), dp(7), dp(7), dp(7))
        share.setOnClickListener { shareDialog(full, url) }
        topbar.addView(share)
        val more = IconView(this, "more", ghBlue(), 23f)
        more.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
        more.setPadding(dp(7), dp(7), dp(7), dp(7))
        more.setOnClickListener { anchor ->
            val pm = android.widget.PopupMenu(this, anchor)
            pm.menu.add("刷新")
            pm.menu.add("在浏览器打开")
            pm.setOnMenuItemClickListener { item ->
                if (item.title == "刷新") { render() } else openBrowser(this, url)
                true
            }
            pm.show()
        }
        topbar.addView(more)
    }

    fun ghBlue(): Int = if (pal.dark) 0xFF58A6FF.toInt() else 0xFF0969DA.toInt()
    fun ghBlueSoft(): Int = if (pal.dark) 0xFF12263A.toInt() else 0xFFDDF4FF.toInt()

    fun buildBottomnav() {
        bottomnav.removeAllViews()
        val s = stack.lastOrNull()
        val show = s is Scr.Root && stack.size == 1 && s.tab != 3
        bottomnav.visibility = if (show) View.VISIBLE else View.GONE
        if (!show) return
        val cur = (s as Scr.Root).tab
        bottomnav.setBackgroundColor(pal.sidebar)
        for (i in TABS.indices) {
            val item = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(6), dp(6), dp(6), dp(6))
                isClickable = true
                background = if (i == cur) Ui.rounded(this@MainActivity, pal.accentSoft, 18f) else null
            }
            val ic = IconView(this, TAB_ICONS[i], if (i == cur) pal.accent else pal.muted, 22f)
            item.addView(ic)
            item.addView(Ui.spacer(this@MainActivity, 2))
            val tv = Ui.label(this, TABS[i], 11f, if (i == cur) pal.accent else pal.muted, i == cur)
            tv.gravity = Gravity.CENTER
            item.addView(tv)
            item.setOnClickListener { if (cur != i) openRoot(i) }
            bottomnav.addView(item, LinearLayout.LayoutParams(0, -2, 1f).apply { setMargins(dp(3), dp(3), dp(3), dp(4)) })
        }
    }

    // ================= 通用后台加载 =================
    private val bgPool: java.util.concurrent.ExecutorService by lazy {
        java.util.concurrent.Executors.newFixedThreadPool(4) { r -> Thread(r, "macang-net").apply { isDaemon = true } }
    }
    fun <T> bg(load: () -> T, done: (T?, String?) -> Unit) {
        val g = gen
        bgPool.execute {
            // 页面已切换或重复触发时，直接丢弃排队任务，避免堆积线程拖死界面
            if (g != gen || isFinishing || isDestroyed) return@execute
            var res: T? = null
            var err: String? = null
            try { res = load() } catch (e: Exception) { err = e.message ?: "加载失败" }
            runOnUiThread { if (g == gen && !isFinishing && !isDestroyed) done(res, err) }
        }
    }
    override fun onDestroy() { gen++; super.onDestroy() }

    fun loadingView(text: String = "正在加载…"): View {
        val v = Ui.vbox(this, 20, 28)
        v.gravity = Gravity.CENTER_HORIZONTAL
        val tv = Ui.label(this, "◌  $text", 13.5f, pal.fgMuted(), false)
        v.addView(tv)
        return v
    }

    fun errorView(msg: String, retry: () -> Unit): View {
        val v = Ui.vbox(this, 16, 14)
        v.background = Ui.rounded(this, 0xFFFFEBE9.toInt().let { if (pal.dark) 0xFF2D1214.toInt() else it }, 22f, pal.red, 1f)
        v.addView(Ui.label(this, msg, 13.5f, pal.red, false))
        v.addView(Ui.spacer(this, 8))
        val b = Ui.button(this, "重试", 12.5f, pal.red, pal.card, 8f, 12, 6, true, pal.red)
        b.setOnClickListener { retry() }
        v.addView(b)
        return v
    }

    fun emptyView(title: String, sub: String): View {
        val v = Ui.vbox(this, 14, 36)
        v.gravity = Gravity.CENTER
        v.addView(Ui.label(this, title, 15.5f, pal.text, true).also { it.gravity = Gravity.CENTER })
        v.addView(Ui.spacer(this, 6))
        v.addView(Ui.label(this, sub, 13f, pal.fgMuted(), false).also { it.gravity = Gravity.CENTER })
        return v
    }

    fun scrollPage(child: View): View {
        val sc = ScrollView(this).apply { isFillViewport = true; setBackgroundColor(pal.bg); overScrollMode = View.OVER_SCROLL_NEVER; isVerticalScrollBarEnabled = false }
        val wrap = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(8), dp(16), dp(32))
        }
        wrap.addView(child, LinearLayout.LayoutParams(-1, -2))
        sc.addView(wrap)
        return sc
    }

    // ================= 登录 / 账号 =================
    fun showLoginDialog(onDone: (() -> Unit)? = null) {
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), dp(4)) }
        box.addView(Ui.label(this, "使用 GitHub 个人访问令牌登录", 15f, pal.text, true))
        box.addView(Ui.spacer(this, 4))
        box.addView(Ui.label(this, "码仓只在本机保存令牌。运行工作流需写入权限：classic token 请勾选 repo、workflow 与 read:user；fine-grained 令牌请授权目标仓库，并把 Actions 设为 Read and write。", 12f, pal.fgMuted(), false))
        box.addView(Ui.spacer(this, 10))
        val input = EditText(this).apply {
            hint = "粘贴令牌（ghp_ 或 github_pat_ 开头）"
            setTextSize(14f); setTextColor(pal.text); setHintTextColor(pal.fgMuted())
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            background = Ui.rounded(this@MainActivity, pal.sidebar, 9f, pal.border, 1f)
            setPadding(dp(10), dp(10), dp(10), dp(10))
            minHeight = dp(44)
        }
        box.addView(input)
        box.addView(Ui.spacer(this, 10))
        var dlgRef: AlertDialog? = null
        val saved = store.accounts().filter { it.login != store.currentLogin || store.token().isBlank() }
        for (a in saved) {
            val row = Ui.hbox(this)
            val nm = Ui.label(this, "@${a.login}", 13.5f, pal.text, true)
            nm.layoutParams = LinearLayout.LayoutParams(0, -2, 1f)
            row.addView(nm)
            val sw = Ui.button(this, "切换", 12f, pal.accent, pal.accentSoft, 8f, 10, 5, true)
            sw.setOnClickListener { store.currentLogin = a.login; Api.clearCache(); toast("已切换到 @${a.login}"); dlgRef?.dismiss(); onDone?.invoke() }
            row.addView(sw)
            row.addView(Ui.hspace(this, 8))
            val rm = Ui.button(this, "移除", 12f, pal.red, pal.card, 8f, 10, 5, true, pal.border)
            rm.setOnClickListener { store.removeAccount(a.login); if (store.currentLogin.isBlank()) Api.clearCache() }
            row.addView(rm)
            box.addView(row)
            box.addView(Ui.spacer(this, 6))
        }
        box.addView(Ui.spacer(this, 2))
        val dlg = AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("登录", null).create()
        dlgRef = dlg
        dlg.setOnShowListener {
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setTextColor(pal.accent)
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val tok = input.text.toString().trim()
                if (tok.isBlank()) { toast("请先粘贴访问令牌"); return@setOnClickListener }
                dlg.dismiss()
                val pd = ProgressDialog.show(this, "", "正在验证令牌…", true, false)
                val g = gen
                Thread {
                    var login = ""; var name = ""; var err: String? = null
                    try {
                        val o = JSONObject(Net.request(store.apiBase + "/user", "GET", mapOf("Accept" to "application/vnd.github+json", "Authorization" to "token $tok")))
                        login = if (o.isNull("login")) "" else o.optString("login")
                        name = if (o.isNull("name")) "" else o.optString("name")
                        if (login.isBlank()) err = "令牌无效：未返回用户信息"
                    } catch (e: Net.HttpError) {
                        err = if (e.code == 401) "令牌无效或已过期（401）" else "验证失败（HTTP ${e.code}）"
                    } catch (e: Exception) { err = "网络错误：${e.message}" }
                    runOnUiThread {
                        try { pd.dismiss() } catch (_: Exception) {}
                        if (err != null) { toast(err!!) } else {
                            store.saveAccount(login, tok, name)
                            Api.clearCache()
                            toast("已登录 @$login")
                            onDone?.invoke()
                        }
                    }
                }.start()
            }
        }
        dlg.show()
    }

    // ================= 新建 / 更多 =================
    fun showCreateDialog() {
        val items = arrayOf("新建仓库", "新建 Issue", "新建代码片段(Gist)", "通知", "我的代码片段", "刷新数据")
        val dlg = AlertDialog.Builder(this).setTitle("操作").setItems(items) { _, which ->
            when (which) {
                0 -> newRepoDialog()
                1 -> newIssueDialog()
                2 -> newGistDialog()
                3 -> { if (store.token().isBlank()) showLoginDialog { push(Scr.Notifs) } else push(Scr.Notifs) }
                4 -> { if (store.token().isBlank()) showLoginDialog { push(Scr.Gists) } else push(Scr.Gists) }
                5 -> refreshAll()
            }
        }.create()
        dlg.show()
        dlg.window?.setBackgroundDrawable(Ui.rounded(this, pal.card, 28f))
    }

    fun field(hint: String, multi: Boolean = false, password: Boolean = false): EditText = EditText(this).apply {
        this.hint = hint
        setTextSize(14f); setTextColor(pal.text); setHintTextColor(pal.fgMuted())
        background = Ui.rounded(this@MainActivity, pal.sidebar, 9f, pal.border, 1f)
        setPadding(dp(10), dp(10), dp(10), dp(10))
        inputType = if (multi) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE else if (password) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD else InputType.TYPE_CLASS_TEXT
        if (multi) { minLines = 4; gravity = Gravity.TOP }
    }

    fun newRepoDialog() {
        val box = Ui.vbox(this, 20, 10)
        box.addView(Ui.label(this, "新建仓库", 16f, pal.text, true)); box.addView(Ui.spacer(this, 8))
        val name = field("仓库名称（必填）"); box.addView(name); box.addView(Ui.spacer(this, 8))
        val desc = field("简介（可选）"); box.addView(desc); box.addView(Ui.spacer(this, 8))
        val priv = android.widget.CheckBox(this).apply { text = "私有仓库"; setTextColor(pal.text); textSize = 13.5f }
        box.addView(priv)
        val dlg = AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("创建", null).create()
        dlg.setOnShowListener {
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val n = name.text.toString().trim()
                if (n.isBlank()) { toast("请输入仓库名称"); return@setOnClickListener }
                if (store.token().isBlank()) { dlg.dismiss(); showLoginDialog(); return@setOnClickListener }
                dlg.dismiss()
                val pd = ProgressDialog.show(this, "", "正在创建仓库…", true, false)
                bg({
                    val b = JSONObject().put("name", n).put("description", desc.text.toString()).put("private", priv.isChecked).put("auto_init", true)
                    Api.send(this, "POST", "/user/repos", b)
                    val o = store.current()?.login ?: ""
                    "$o/$n"
                }) { res, err ->
                    try { pd.dismiss() } catch (_: Exception) {}
                    if (err != null) toast(err) else { Api.clearCache(); toast("仓库已创建"); if (res != null) push(Scr.Repo(res)) }
                }
            }
        }
        dlg.show()
    }

    fun newIssueDialog() {
        val box = Ui.vbox(this, 20, 10)
        box.addView(Ui.label(this, "新建 Issue", 16f, pal.text, true)); box.addView(Ui.spacer(this, 8))
        val repo = field("仓库（owner/name）"); box.addView(repo); box.addView(Ui.spacer(this, 8))
        val title = field("标题（必填）"); box.addView(title); box.addView(Ui.spacer(this, 8))
        val body = field("内容（支持 Markdown）", true); box.addView(body)
        val dlg = AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("提交", null).create()
        dlg.setOnShowListener {
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val r = repo.text.toString().trim(); val t = title.text.toString().trim()
                if (r.isBlank() || t.isBlank()) { toast("请填写仓库和标题"); return@setOnClickListener }
                if (store.token().isBlank()) { dlg.dismiss(); showLoginDialog(); return@setOnClickListener }
                dlg.dismiss()
                val pd = ProgressDialog.show(this, "", "正在提交…", true, false)
                bg({
                    val o = Api.send(this, "POST", "/repos/$r/issues", JSONObject().put("title", t).put("body", body.text.toString()))
                    o?.optInt("number", 0) ?: 0
                }) { num, err ->
                    try { pd.dismiss() } catch (_: Exception) {}
                    if (err != null) toast(err) else { toast("Issue 已创建"); Api.clearCache(); push(Scr.Issue(r, num ?: 0, false)) }
                }
            }
        }
        dlg.show()
    }

    fun newGistDialog() {
        val box = Ui.vbox(this, 20, 10)
        box.addView(Ui.label(this, "新建代码片段（私密 Gist）", 16f, pal.text, true)); box.addView(Ui.spacer(this, 8))
        val desc = field("描述（可选）"); box.addView(desc); box.addView(Ui.spacer(this, 8))
        val fname = field("文件名，例如 notes.md"); box.addView(fname); box.addView(Ui.spacer(this, 8))
        val bodyF = field("内容", true); box.addView(bodyF)
        val dlg = AlertDialog.Builder(this).setView(box).setNegativeButton("取消", null).setPositiveButton("创建", null).create()
        dlg.setOnShowListener {
            dlg.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val fn = fname.text.toString().trim()
                if (fn.isBlank()) { toast("请输入文件名"); return@setOnClickListener }
                if (store.token().isBlank()) { dlg.dismiss(); showLoginDialog(); return@setOnClickListener }
                dlg.dismiss()
                val pd = ProgressDialog.show(this, "", "正在创建…", true, false)
                bg({
                    val files = JSONObject().put(fn, JSONObject().put("content", bodyF.text.toString()))
                    Api.send(this, "POST", "/gists", JSONObject().put("description", desc.text.toString()).put("public", false).put("files", files))
                    true
                }) { _, err ->
                    try { pd.dismiss() } catch (_: Exception) {}
                    if (err != null) toast(err) else { toast("Gist 已创建"); Api.clearCache(); if (stack.last() == Scr.Gists) render() else push(Scr.Gists) }
                }
            }
        }
        dlg.show()
    }

    fun showTextDialog(title: String, text: String, onEdit: (() -> Unit)? = null) {
        val tv = Ui.label(this, text, 13.5f, pal.text, false)
        tv.setPadding(dp(20), dp(10), dp(20), dp(10))
        tv.setTextIsSelectable(true)
        val sc = ScrollView(this).apply { addView(tv) }
        val b = AlertDialog.Builder(this).setTitle(title).setView(sc).setPositiveButton("关闭", null)
        if (onEdit != null) b.setNeutralButton("编辑", null)
        val dlg = b.create()
        dlg.setOnShowListener {
            if (onEdit != null) dlg.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener { dlg.dismiss(); onEdit.invoke() }
        }
        dlg.show()
    }
}

// 把调色板字段名映射为旧 Ui.kt 使用的 text/text2 命名
fun Palette.fgMuted(): Int = muted
