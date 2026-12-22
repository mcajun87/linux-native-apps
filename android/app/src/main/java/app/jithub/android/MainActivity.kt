package app.jithub.android

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextWatcher
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.TextView

data class QuickEntry(val icon: String, val title: String, val sub: String, val cls: Class<*>)

class MainActivity : Activity() {
    lateinit var store: Store
    lateinit var pal: Palette
    lateinit var w: Widgets
    lateinit var content: FrameLayout
    lateinit var navBar: LinearLayout
    lateinit var searchEdit: EditText
    var tab = 0
    var query = ""
    var themeDark = false

    // 分类页状态
    var catFilter: String? = null
    var sortMode = 0 // 0 最受欢迎 1 最近更新 2 按名称
    var availMode = 0 // 0 全部 1 Android 可安装 2 Web 3 仅其他平台
    var appsShown = 40

    // 排行页
    var chartsTab = 0

    // 发现页轮播
    var heroIdx = 0
    val handler = Handler(Looper.getMainLooper())
    val heroRunnable = object : Runnable {
        override fun run() {
            if (tab == 0 && query.isEmpty() && !isFinishing) {
                heroIdx++
                buildExplore()
            }
            handler.postDelayed(this, 8000)
        }
    }

    val tabs = listOf("发现" to "compass", "分类" to "grid", "排行" to "chart", "每月" to "book", "我的" to "library")

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = Store(this)
        themeDark = store.isDark()
        pal = palette(themeDark)
        w = Widgets(this, pal)
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.card
        val uiFlag = window.decorView.systemUiVisibility
        window.decorView.systemUiVisibility = if (themeDark) (uiFlag and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()) else (uiFlag or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR)
        try {
            Repo.load(this)
            Downloads.init(this)
        } catch (_: Exception) {}
        setContentView(buildRoot())
        tab = intent.getIntExtra("tab", 0)
        showTab(tab)
        Downloads.onChange = { runOnUiThread { if (tab == TABS_MINE && query.isEmpty()) refreshDownloadsBox() } }
        handler.postDelayed(heroRunnable, 8000)
    }

    override fun onNewIntent(intent: Intent?) {
        super.onNewIntent(intent)
        val t = intent?.getIntExtra("tab", -1) ?: -1
        if (t >= 0) showTab(t)
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    private fun buildRoot(): View {
        val root = LinearLayout(this)
        root.orientation = LinearLayout.VERTICAL
        root.setBackgroundColor(pal.bg)

        // ---------- 顶栏：搜索框 + AI 助手 + 同步 ----------
        val top = Ui.hbox(this)
        top.setPadding(dp(14), dp(10), dp(14), dp(8))
        val sbox = Ui.hbox(this)
        sbox.background = Ui.rounded(this, pal.card, 12f, pal.border, 1f)
        sbox.setPadding(dp(10), dp(4), dp(8), dp(4))
        sbox.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        sbox.addView(IconView(this, "search", pal.muted, 18f))
        sbox.addView(Ui.hspace(this, 6))
        searchEdit = EditText(this)
        searchEdit.hint = "搜索应用、分类或 GitHub 仓库"
        searchEdit.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14.5f)
        searchEdit.setTextColor(pal.text)
        searchEdit.setHintTextColor(pal.muted)
        searchEdit.background = null
        searchEdit.setPadding(0, dp(6), 0, dp(6))
        searchEdit.isSingleLine = true
        searchEdit.imeOptions = EditorInfo.IME_ACTION_SEARCH
        searchEdit.inputType = android.text.InputType.TYPE_CLASS_TEXT
        searchEdit.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        sbox.addView(searchEdit)
        top.addView(sbox)
        top.addView(Ui.hspace(this, 8))
        val aiBtn = FrameLayout(this)
        aiBtn.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
        aiBtn.background = Ui.rounded(this, pal.accentSoft, 12f)
        val aiIc = IconView(this, "sparkle", pal.accent, 20f)
        aiIc.layoutParams = FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER)
        aiBtn.addView(aiIc)
        aiBtn.setOnClickListener { startActivity(Intent(this, AssistantActivity::class.java)) }
        top.addView(aiBtn)
        top.addView(Ui.hspace(this, 6))
        val syncBtn = Ui.button(this, "同步", 13f, pal.accent, pal.accentSoft, 12f, 12, 9)
        syncBtn.setOnClickListener { doSync(syncBtn) }
        top.addView(syncBtn)
        root.addView(top)

        // ---------- 内容区 ----------
        content = FrameLayout(this)
        content.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        root.addView(content)

        // ---------- 底部导航 ----------
        val navWrap = Ui.vbox(this)
        navWrap.setBackgroundColor(pal.card)
        navWrap.addView(Ui.divider(this, pal))
        navBar = Ui.hbox(this)
        navBar.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56))
        for ((i, t) in tabs.withIndex()) {
            val item = Ui.vbox(this)
            item.gravity = Gravity.CENTER
            item.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)
            item.isClickable = true
            item.setOnClickListener { showTab(i) }
            navBar.addView(item)
        }
        navWrap.addView(navBar)
        root.addView(navWrap)

        searchEdit.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) {
                query = s?.toString() ?: ""
                renderCurrent()
            }
        })
        searchEdit.setOnEditorActionListener { _, _, _ ->
            hideKeyboard()
            true
        }
        return root
    }

    fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

    fun hideKeyboard() {
        try {
            val imm = getSystemService(INPUT_METHOD_SERVICE) as android.view.inputmethod.InputMethodManager
            imm.hideSoftInputFromWindow(searchEdit.windowToken, 0)
        } catch (_: Exception) {}
    }

    fun doSync(btn: TextView) {
        btn.text = "同步中…"
        btn.isEnabled = false
        Thread {
            val msg = try {
                Repo.syncCatalog(applicationContext)
            } catch (e: Exception) {
                "同步失败：${e.message}"
            }
            runOnUiThread {
                btn.text = "同步"
                btn.isEnabled = true
                w.toast(msg)
                if (query.isEmpty()) renderCurrent()
            }
        }.start()
    }

    fun updateNav() {
        for (i in 0 until navBar.childCount) {
            val item = navBar.getChildAt(i) as LinearLayout
            item.removeAllViews()
            val active = i == tab && query.isEmpty()
            val col = if (active) pal.accent else pal.muted
            val ic = IconView(this, tabs[i].second, col, 21f)
            ic.layoutParams = LinearLayout.LayoutParams(dp(21), dp(21)).apply { gravity = Gravity.CENTER_HORIZONTAL }
            item.addView(ic)
            val tv = Ui.label(this, tabs[i].first, 11f, col, active)
            tv.setPadding(0, dp(3), 0, 0)
            item.addView(tv)
            if (active) {
                item.background = Ui.rounded(this, pal.accentSoft, 12f)
            } else {
                item.background = null
            }
        }
    }

    fun showTab(i: Int) {
        if (i == 3) {
            // 每月精选是独立页面，不改变底部选中项
            startActivity(Intent(this, MonthlyActivity::class.java))
            updateNav()
            return
        }
        tab = i
        query = ""
        if (searchEdit.text.toString().isNotEmpty()) {
            searchEdit.setText("")
        } else {
            renderCurrent()
        }
    }

    fun renderCurrent() {
        updateNav()
        content.removeAllViews()
        if (query.isNotBlank()) {
            buildSearch()
            return
        }
        when (tab) {
            0 -> buildExplore()
            1 -> buildApps()
            2 -> buildCharts()
            else -> buildMine()
        }
    }

    fun scrollPage(): ScrollView {
        val sv = ScrollView(this)
        sv.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        sv.isFillViewport = true
        sv.setBackgroundColor(pal.bg)
        sv.overScrollMode = View.OVER_SCROLL_NEVER
        return sv
    }

    fun pageColumn(): LinearLayout {
        val col = Ui.vbox(this)
        col.setPadding(dp(14), dp(4), dp(14), dp(24))
        col.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        return col
    }

    // ======================= 搜索 =======================
    fun buildSearch() {
        val col = pageColumn()
        val hits = Repo.search(query.trim())
        col.addView(w.sectionTitle("搜索结果", "${hits.size} 个结果"))
        if (hits.isEmpty()) {
            col.addView(Ui.card(this, pal).apply {
                addView(Ui.label(this@MainActivity, "没有找到匹配的应用。试试更短的关键词，或按分类浏览。", 14f, pal.text2))
            })
        } else {
            val limit = minOf(hits.size, 80)
            for (i in 0 until limit) {
                val app = hits[i]
                col.addView(w.appCard(app) { openDetail(app.fullName) })
            }
            if (hits.size > limit) col.addView(Ui.label(this, "仅显示前 $limit 个结果，可换更精确的关键词", 12.5f, pal.muted))
        }
        val sv = scrollPage()
        sv.addView(col)
        content.addView(sv)
    }

    fun openDetail(fullName: String) {
        startActivity(Intent(this, DetailActivity::class.java).putExtra("fullName", fullName))
    }

    // ======================= 发现 =======================
    val heroRepos = listOf("rustdesk/rustdesk", "siyuan-note/siyuan", "localsend/localsend", "qier222/YesPlayMusic", "microsoft/PowerToys")
    val picks = listOf(
        "microsoft/PowerToys", "rustdesk/rustdesk", "siyuan-note/siyuan", "Flow-Launcher/Flow.Launcher", "GopeedLab/gopeed",
        "qier222/YesPlayMusic", "microsoft/terminal", "Genymobile/scrcpy", "team-spotube/spotube", "localsend/localsend",
        "ShareX/ShareX", "obsproject/obs-studio", "FreeCAD/FreeCAD", "pbatard/rufus", "marktext/marktext",
    )

    fun buildExplore() {
        val col = pageColumn()

        // ---------- Hero 轮播 ----------
        val heroes = heroRepos.mapNotNull { Repo.find(it) }.ifEmpty { Repo.apps.take(5) }
        if (heroes.isNotEmpty()) {
            val app = heroes[heroIdx % heroes.size]
            val hero = Ui.vbox(this)
            hero.setPadding(dp(18), dp(16), dp(18), dp(14))
            hero.background = Ui.rounded(this, 0xFF0F1A33.toInt(), 18f)
            hero.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            val tag = Ui.label(this, "精选推荐  ·  ${heroIdx % heroes.size + 1}/${heroes.size}", 11.5f, 0xFF9FB2D4.toInt())
            hero.addView(tag)
            hero.addView(Ui.vspace(this, pal, 6))
            hero.addView(Ui.label(this, app.title, 26f, Color.WHITE, true))
            val sum = Ui.label(this, app.summary, 14f, 0xFFD7E1F5.toInt())
            sum.setPadding(0, dp(4), 0, 0)
            sum.maxLines = 2
            hero.addView(sum)
            hero.addView(Ui.vspace(this, pal, 6))
            hero.addView(Ui.label(this, "${Repo.catLabel(Repo.primaryGroup(app))} · ★ ${Repo.hot(app.stars)}", 12.5f, 0xFF9FB2D4.toInt()))
            hero.addView(Ui.vspace(this, pal, 10))
            val row = Ui.hbox(this)
            val go = Ui.button(this, "查看详情  →", 13.5f, 0xFF101828.toInt(), Color.WHITE, 20f, 18, 9)
            go.setOnClickListener { openDetail(app.fullName) }
            row.addView(go)
            row.addView(View(this).apply { layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
            val next = Ui.button(this, "下一个 ›", 12.5f, 0xFFD7E1F5.toInt(), 0x33FFFFFF, 18f, 12, 8, false)
            next.setOnClickListener {
                heroIdx++
                buildExplore()
            }
            row.addView(next)
            hero.addView(row)
            col.addView(hero)
            col.addView(Ui.spacer(this, 6))
        }

        // ---------- 精选应用 ----------
        col.addView(w.sectionTitle("精选应用", action = "查看全部") { showTab(1) })
        val pickApps = picks.mapNotNull { Repo.find(it) }.take(6)
        for (a in pickApps) col.addView(w.appCard(a) { openDetail(a.fullName) })

        // ---------- 开源替代 / 每月精选 快捷入口 ----------
        col.addView(w.sectionTitle("逛一逛"))
        val entries = listOf(
            QuickEntry("swap", "开源替代", "按用途找可替代商业软件的开源方案", AltsActivity::class.java),
            QuickEntry("book", "每月精选", "HelloGitHub 月刊 · 24 期精选项目", MonthlyActivity::class.java),
            QuickEntry("sparkle", "AI 助手", "不知道装什么？告诉助手你想做什么", AssistantActivity::class.java),
        )
        for ((ic, title, sub, cls) in entries) {
            val card = Ui.hbox(this)
            card.setPadding(dp(14), dp(12), dp(14), dp(12))
            card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
            card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(8) }
            val icBox = FrameLayout(this)
            icBox.layoutParams = LinearLayout.LayoutParams(dp(40), dp(40))
            icBox.background = Ui.rounded(this, pal.accentSoft, 11f)
            val iv = IconView(this, ic, pal.accent, 21f)
            iv.layoutParams = FrameLayout.LayoutParams(dp(21), dp(21), Gravity.CENTER)
            icBox.addView(iv)
            card.addView(icBox)
            card.addView(Ui.hspace(this, 12))
            val c = Ui.vbox(this)
            c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            c.addView(Ui.label(this, title, 15f, pal.text, true))
            c.addView(Ui.label(this, sub, 12f, pal.muted))
            card.addView(c)
            val nx = IconView(this, "next", pal.muted, 18f)
            card.addView(nx)
            card.setOnClickListener { startActivity(Intent(this, cls)) }
            col.addView(card)
        }

        // ---------- 热门排行 ----------
        col.addView(w.sectionTitle("热门排行", action = "查看全部") { showTab(2) })
        for ((i, a) in Repo.apps.take(6).withIndex()) {
            col.addView(w.rankRow(a, i, "★ ${Repo.hot(a.stars)}", "") { openDetail(a.fullName) })
        }

        val sv = scrollPage()
        sv.addView(col)
        content.removeAllViews()
        content.addView(sv)
    }

    // ======================= 分类 =======================
    fun spinnerAdapter(items: List<String>): ArrayAdapter<String> =
        object : ArrayAdapter<String>(this, android.R.layout.simple_spinner_item, items) {
            override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                val tv = Ui.label(this@MainActivity, items[position], 13.5f, pal.text)
                tv.setPadding(dp(10), dp(6), dp(6), dp(6))
                return tv
            }
            override fun getDropDownView(position: Int, convertView: View?, parent: ViewGroup): View {
                val tv = Ui.label(this@MainActivity, items[position], 14f, pal.text)
                tv.setPadding(dp(14), dp(10), dp(14), dp(10))
                tv.setBackgroundColor(pal.card)
                return tv
            }
        }

    fun filteredApps(): List<AppInfo> {
        var list = Repo.apps.filter { a ->
            val okCat = catFilter == null || a.groups.contains(catFilter)
            val okAvail = when (availMode) {
                1 -> a.dl("android") != null
                2 -> a.webUrl() != null
                3 -> a.dl("android") == null && a.webUrl() == null
                else -> true
            }
            okCat && okAvail
        }
        list = when (sortMode) {
            1 -> list.sortedByDescending { it.pushedAt }
            2 -> list.sortedBy { it.title.lowercase() }
            else -> list
        }
        return list
    }

    fun buildApps() {
        val col = pageColumn()
        val list = filteredApps()
        col.addView(w.pageHeader("全部应用", "${list.size} 款 · Android 可安装 ${Repo.apps.count { it.dl("android") != null }} 款"))

        // 分类 chips
        val chipScroll = HorizontalScrollView(this)
        chipScroll.isHorizontalScrollBarEnabled = false
        val chips = Ui.hbox(this)
        fun addChip(text: String, active: Boolean, onClick: () -> Unit) {
            val c = Ui.button(this, text, 13f, if (active) Color.WHITE else pal.text2, if (active) pal.accent else pal.card, 17f, 13, 7, active, if (active) 0 else pal.border)
            c.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
            c.setOnClickListener { onClick() }
            chips.addView(c)
        }
        addChip("全部分类", catFilter == null) { catFilter = null; buildApps() }
        for ((id, label) in Repo.CATS) {
            addChip(label, catFilter == id) { catFilter = if (catFilter == id) null else id; buildApps() }
        }
        chipScroll.addView(chips)
        col.addView(chipScroll)
        col.addView(Ui.spacer(this, 8))

        // 排序 / 可用性 下拉
        val spRow = Ui.hbox(this)
        val sorts = listOf("最受欢迎", "最近更新", "按名称")
        val sp1 = Spinner(this)
        sp1.adapter = spinnerAdapter(sorts)
        sp1.setSelection(sortMode)
        sp1.background = Ui.rounded(this, pal.card, 10f, pal.border, 1f)
        sp1.setPadding(dp(10), dp(6), dp(6), dp(6))
        sp1.layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f).apply { rightMargin = dp(8) }
        sp1.onItemSelectedListener = object : android.widget.AdapterView.OnItemSelectedListener {
            override fun onItemSelected(parent: android.widget.AdapterView<*>?, view: View?, position: Int, id: Long) {
                if (sortMode != position) { sortMode = position; appsShown = 40; buildApps() }
            }
            override fun onNothingSelected(parent: android.widget.AdapterView<*>?) {}
        }
        spRow.addView(sp1)
        val avails = listOf("全部应用", "Android 可安装", "Web 应用", "仅其他平台")
        val sp2 = Spinner(this)
        sp2.adapter = spinnerAdapter(avails)
        sp2.setSelection(availMode)
        sp2.background = Ui.rounded(this, pal.card, 10f, pal.border, 1f)
        sp2.setPadding(dp(10), dp(6), dp(6), dp(6))
        sp2.layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f)
        sp2.onItemSelectedListener = object : android.widget.AdapterView.OnItemSelectedListener {
            override fun onItemSelected(parent: android.widget.AdapterView<*>?, view: View?, position: Int, id: Long) {
                if (availMode != position) { availMode = position; appsShown = 40; buildApps() }
            }
            override fun onNothingSelected(parent: android.widget.AdapterView<*>?) {}
        }
        spRow.addView(sp2)
        col.addView(spRow)
        col.addView(Ui.spacer(this, 10))

        if (list.isEmpty()) {
            col.addView(Ui.card(this, pal).apply { addView(Ui.label(this@MainActivity, "没有符合条件的应用，换个分类或筛选条件试试。", 14f, pal.text2)) })
        } else {
            val n = minOf(list.size, appsShown)
            for (i in 0 until n) {
                val a = list[i]
                col.addView(w.appCard(a) { openDetail(a.fullName) })
            }
            if (list.size > n) {
                val more = Ui.button(this, "加载更多（还有 ${list.size - n} 款）", 13.5f, pal.accent, pal.accentSoft, 12f, 16, 11)
                more.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
                more.setOnClickListener { appsShown += 40; buildApps() }
                col.addView(more)
            }
        }
        val sv = scrollPage()
        sv.addView(col)
        content.removeAllViews()
        content.addView(sv)
    }

    // ======================= 排行 =======================
    fun buildCharts() {
        val col = pageColumn()
        col.addView(w.pageHeader("热门排行", "目录更新于 ${Repo.dateCn(Repo.generatedAt)}"))
        val chips = Ui.hbox(this)
        for ((i, label) in listOf("最多星标", "最多 Fork", "最近更新").withIndex()) {
            val active = chartsTab == i
            val c = Ui.button(this, label, 13f, if (active) Color.WHITE else pal.text2, if (active) pal.accent else pal.card, 17f, 14, 7, active, if (active) 0 else pal.border)
            c.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
            c.setOnClickListener { chartsTab = i; buildCharts() }
            chips.addView(c)
        }
        col.addView(chips)
        col.addView(Ui.spacer(this, 8))
        val ids = Repo.apps.toMutableList()
        when (chartsTab) {
            0 -> ids.sortByDescending { it.stars }
            1 -> ids.sortByDescending { it.forks }
            else -> {
                val f = ids.filter { it.stars >= 500 }
                ids.clear(); ids.addAll(f.sortedByDescending { it.pushedAt })
            }
        }
        for ((rank, a) in ids.take(60).withIndex()) {
            val (right, note) = when (chartsTab) {
                0 -> "★ ${Repo.hot(a.stars)}" to ""
                1 -> "${Repo.hot(a.forks)} forks" to ""
                else -> Repo.dateOnly(a.pushedAt) to Repo.ago(a.pushedAt)
            }
            col.addView(w.rankRow(a, rank, right, note) { openDetail(a.fullName) })
        }
        val sv = scrollPage()
        sv.addView(col)
        content.removeAllViews()
        content.addView(sv)
    }

    companion object {
        const val TABS_MINE = 4
    }
}