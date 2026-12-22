package app.jithub.android

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.os.Bundle
import android.text.Html
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ArrayAdapter
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.TextView
import java.io.File

class DetailActivity : Activity() {
    lateinit var store: Store
    lateinit var pal: Palette
    lateinit var w: Widgets
    lateinit var app: AppInfo
    var platform = "android"
    var tab = 0
    var readme: String? = null
    var readmeErr: String? = null
    var readmeLoading = true
    var relTag: String? = null
    var relDate: String? = null
    var relBody: String? = null
    var relErr: String? = null
    var relLoading = true
    lateinit var contentCol: LinearLayout
    lateinit var tabBox: LinearLayout
    lateinit var tabRow: LinearLayout
    var favBtn: TextView? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = Store(this)
        val dark = store.isDark()
        pal = palette(dark)
        w = Widgets(this, pal)
        w.windowColors()
        val full = intent.getStringExtra("fullName") ?: ""
        val a = Repo.find(full)
        if (a == null) {
            finish()
            return
        }
        app = a
        platform = when {
            app.dl("android") != null -> "android"
            app.platforms().isNotEmpty() -> app.platforms()[0].first
            else -> "web"
        }
        buildUi()
        fetchReadme()
        fetchRelease()
    }

    fun Widgets.windowColors() {
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.bg
    }

    fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

    fun buildUi() {
        val root = Ui.vbox(this)
        root.setBackgroundColor(pal.bg)
        favBtn = Ui.button(this, if (store.isFavorite(app.fullName)) "♥ 已收藏" else "♡ 收藏", 13f, pal.red, mix(pal.card, pal.red, 0.12f), 18f, 14, 7)
        favBtn!!.setOnClickListener {
            val on = store.toggleFavorite(app.fullName)
            favBtn?.text = if (on) "♥ 已收藏" else "♡ 收藏"
            w.toast(if (on) "已收藏 · ${app.title}" else "已取消收藏 · ${app.title}")
        }
        root.addView(w.backHeader("应用详情", { finish() }, favBtn))

        val sv = ScrollView(this)
        sv.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        sv.isFillViewport = true
        sv.overScrollMode = View.OVER_SCROLL_NEVER
        contentCol = Ui.vbox(this)
        contentCol.setPadding(dp(14), dp(2), dp(14), dp(28))
        contentCol.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        sv.addView(contentCol)
        root.addView(sv)
        setContentView(root)
        buildHeaderCard()
        buildTabs()
    }

    fun buildHeaderCard() {
        val card = Ui.card(this, pal, 16f)
        card.setPadding(dp(16), dp(16), dp(16), dp(16))
        val top = Ui.hbox(this)
        top.gravity = Gravity.TOP
        val iconBox = w.appIcon(app.fullName, app.title, 72)
        top.addView(iconBox)
        top.addView(Ui.hspace(this, 14))
        val c = Ui.vbox(this)
        c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        c.addView(Ui.label(this, app.title, 21f, pal.text, true))
        val repo = Ui.label(this, app.fullName, 12f, pal.muted)
        repo.setOnClickListener { Net.openExternal(this, app.url) }
        c.addView(repo)
        c.addView(Ui.vspace(this, pal, 4))
        val meta = "${Repo.catLabel(Repo.primaryGroup(app))} · ★ ${Repo.hot(app.stars)}" +
            (if (app.license.isNotEmpty() && app.license != "NOASSERTION") " · ${app.license}" else "")
        c.addView(Ui.label(this, meta, 12.5f, pal.text2))
        if (app.version.isNotEmpty()) {
            val v = Ui.pill(this, app.version, pal.text2, pal.card2, 11.5f)
            v.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(5) }
            c.addView(v)
        }
        top.addView(c)
        card.addView(top)
        val sum = Ui.label(this, app.summary, 14.5f, pal.text)
        sum.setPadding(0, dp(10), 0, 0)
        card.addView(sum)

        // 下载框
        val box = Ui.vbox(this)
        box.setPadding(dp(14), dp(12), dp(14), dp(12))
        box.background = Ui.rounded(this, pal.card2, 14f)
        box.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }
        val pr = Ui.hbox(this)
        val plats = app.platforms()
        if (plats.isEmpty()) {
            pr.addView(Ui.label(this, "Web 应用", 14f, pal.text, true))
        } else {
            val sp = Spinner(this)
            val labels = plats.map { it.second }
            sp.adapter = object : ArrayAdapter<String>(this, android.R.layout.simple_spinner_item, labels) {
                override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
                    val tv = Ui.label(this@DetailActivity, labels[position], 13.5f, pal.text)
                    tv.setPadding(dp(10), dp(6), dp(6), dp(6))
                    return tv
                }
                override fun getDropDownView(position: Int, convertView: View?, parent: ViewGroup): View {
                    val tv = Ui.label(this@DetailActivity, labels[position], 14f, pal.text)
                    tv.setPadding(dp(14), dp(10), dp(14), dp(10))
                    tv.setBackgroundColor(pal.card)
                    return tv
                }
            }
            sp.setSelection(plats.indexOfFirst { it.first == platform }.coerceAtLeast(0))
            sp.background = Ui.rounded(this, pal.card, 10f, pal.border, 1f)
            sp.setPadding(dp(10), dp(5), dp(4), dp(5))
            sp.layoutParams = LinearLayout.LayoutParams(dp(150), dp(40))
            sp.onItemSelectedListener = object : android.widget.AdapterView.OnItemSelectedListener {
                override fun onItemSelected(parent: android.widget.AdapterView<*>?, view: View?, position: Int, id: Long) {
                    if (position in plats.indices) platform = plats[position].first
                }
                override fun onNothingSelected(parent: android.widget.AdapterView<*>?) {}
            }
            pr.addView(sp)
        }
        pr.addView(View(this).apply { layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
        val all = Ui.label(this, "全部发行版 ↗", 12.5f, pal.accent)
        all.setOnClickListener { Net.openExternal(this, app.url + "/releases") }
        pr.addView(all)
        box.addView(pr)
        box.addView(Ui.spacer(this, 8))
        val chosen = app.dl(platform)
        if (chosen != null) {
            val fr = Ui.hbox(this)
            val nm = Ui.label(this, chosen.name, 12.5f, pal.text2)
            nm.maxLines = 1
            nm.ellipsize = android.text.TextUtils.TruncateAt.MIDDLE
            nm.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            fr.addView(nm)
            fr.addView(Ui.hspace(this, 8))
            fr.addView(Ui.label(this, Repo.bytes(chosen.size), 12.5f, pal.muted))
            box.addView(fr)
            box.addView(Ui.spacer(this, 8))
            val dlBtn = Ui.button(this, "↓  下载文件", 14.5f, Color.WHITE, pal.accent, 10f, 16, 12)
            dlBtn.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            dlBtn.setOnClickListener { startDownload() }
            box.addView(dlBtn)
            val hint = Ui.label(this, "文件来自 GitHub Releases 原始地址，国内网络慢时可在「我的 → 设置」开启镜像加速；下载支持暂停与断点续传。", 11.5f, pal.muted)
            hint.setPadding(0, dp(6), 0, 0)
            box.addView(hint)
        } else if (app.webUrl() != null) {
            val web = app.webUrl()!!
            box.addView(Ui.label(this, "Web 应用：$web", 12.5f, pal.text2))
            box.addView(Ui.spacer(this, 8))
            val b = Ui.button(this, "打开 Web 版 ↗", 14.5f, Color.WHITE, pal.accent, 10f, 16, 12)
            b.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            b.setOnClickListener { Net.openExternal(this, web) }
            box.addView(b)
        } else {
            box.addView(Ui.label(this, "该平台暂无目录安装包，可前往 GitHub Releases 查看全部文件。", 12.5f, pal.muted))
        }
        card.addView(box)
        // 链接
        val lr = Ui.hbox(this)
        lr.setPadding(0, dp(10), 0, 0)
        val l1 = Ui.label(this, "访问 GitHub 仓库 ↗", 13f, pal.accent)
        l1.setPadding(0, dp(4), dp(16), dp(4))
        l1.setOnClickListener { Net.openExternal(this, app.url) }
        lr.addView(l1)
        if (app.homepage.isNotEmpty()) {
            val l2 = Ui.label(this, "官网 ↗", 13f, pal.accent)
            l2.setPadding(0, dp(4), 0, dp(4))
            l2.setOnClickListener { Net.openExternal(this, app.homepage) }
            lr.addView(l2)
        }
        card.addView(lr)
        contentCol.addView(card)
    }

    fun buildTabs() {
        tabRow = Ui.hbox(this)
        tabRow.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(4) }
        contentCol.addView(tabRow)
        tabBox = Ui.vbox(this)
        tabBox.setPadding(0, dp(10), 0, 0)
        contentCol.addView(tabBox)
        renderTabs()
        renderTab()
    }

    fun renderTabs() {
        tabRow.removeAllViews()
        for ((i, label) in listOf("项目介绍", "更新日志", "应用截图").withIndex()) {
            val active = tab == i
            val tv = Ui.label(this, label, 15f, if (active) pal.accent else pal.text2, active)
            tv.setPadding(dp(4), dp(8), dp(4), dp(8))
            tv.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(22) }
            tv.setOnClickListener {
                tab = i
                renderTabs()
                renderTab()
            }
            // 下划线容器
            val box = Ui.vbox(this)
            box.addView(tv)
            val line = View(this)
            line.setBackgroundColor(if (active) pal.accent else Color.TRANSPARENT)
            line.layoutParams = LinearLayout.LayoutParams(dp(28), dp(3)).apply { gravity = Gravity.CENTER_HORIZONTAL }
            box.addView(line)
            box.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(14) }
            box.setOnClickListener {
                tab = i
                renderTabs()
                renderTab()
            }
            tabRow.addView(box)
        }
    }

    fun renderTab() {
        tabBox.removeAllViews()
        when (tab) {
            0 -> renderIntro()
            1 -> renderRelease()
            else -> renderShots(false)
        }
    }

    fun renderIntro() {
        tabBox.addView(Ui.label(this, app.summary, 16f, pal.text, true))
        if (app.description.isNotEmpty() && app.description != app.summary) {
            val d = Ui.label(this, app.description, 13.5f, pal.text2)
            d.setPadding(0, dp(4), 0, 0)
            tabBox.addView(d)
        }
        if (app.topics.isNotEmpty()) {
            tabBox.addView(Ui.spacer(this, 8))
            val flow = Ui.hbox(this) // 单行横向滚动
            val hs = android.widget.HorizontalScrollView(this)
            hs.isHorizontalScrollBarEnabled = false
            for (t in app.topics.take(14)) {
                val p = Ui.pill(this, t, pal.text2, pal.card2, 11.5f)
                p.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(6) }
                flow.addView(p)
            }
            hs.addView(flow)
            tabBox.addView(hs)
        }
        if (app.screenshots.isNotEmpty()) {
            tabBox.addView(w.sectionTitle("应用截图"))
            renderShots(true, app.screenshots.take(4))
        }
        tabBox.addView(w.sectionTitle("项目 README"))
        val readmeText = readme
        when {
            readmeText != null -> {
                val card = Ui.card(this, pal)
                card.setPadding(dp(14), dp(12), dp(14), dp(12))
                val cleaned = cleanReadme(readmeText)
                val shown = if (cleaned.length > 4500) cleaned.substring(0, 4500) + "\n…" else cleaned
                card.addView(Ui.label(this, shown, 13f, pal.text2))
                tabBox.addView(card)
                val more = Ui.label(this, "在 GitHub 上查看完整 README ↗", 13f, pal.accent)
                more.setPadding(0, dp(6), 0, dp(6))
                more.setOnClickListener { Net.openExternal(this, app.url + "#readme") }
                tabBox.addView(more)
            }
            readmeLoading -> tabBox.addView(Ui.label(this, "正在获取 README…", 13f, pal.muted))
            else -> {
                tabBox.addView(Ui.label(this, "README 获取失败：${readmeErr ?: "未知错误"}（项目可能没有 README，或 GitHub API 限流）", 13f, pal.muted))
                val retry = Ui.button(this, "重试获取", 13f, pal.accent, pal.accentSoft, 9f, 14, 7)
                retry.setOnClickListener {
                    readmeLoading = true; readmeErr = null
                    renderTab()
                    fetchReadme()
                }
                tabBox.addView(retry)
            }
        }
    }

    fun renderShots(small: Boolean, list: List<String>? = null) {
        val shots = list ?: app.screenshots
        if (shots.isEmpty()) {
            tabBox.addView(Ui.label(this, "这个项目在目录里没有登记应用截图。", 13.5f, pal.text2))
            return
        }
        for (url in shots.take(8)) {
            val iv = ImageView(this)
            iv.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(if (small) 170 else 210)).apply { bottomMargin = dp(10) }
            iv.scaleType = ImageView.ScaleType.FIT_CENTER
            iv.background = Ui.rounded(this, pal.card2, 12f)
            iv.clipToOutline = true
            iv.setOnClickListener { Net.openExternal(this, url) }
            ImageLoader.load(iv, url, pal.card2)
            tabBox.addView(iv)
        }
    }

    fun renderRelease() {
        val tag = relTag
        if (tag != null) {
            val head = Ui.hbox(this)
            head.addView(Ui.pill(this, "最新版本 $tag", pal.green, mix(pal.card, pal.green, 0.14f), 12.5f))
            if (!relDate.isNullOrEmpty()) {
                head.addView(Ui.hspace(this, 8))
                head.addView(Ui.label(this, "发布于 ${Repo.dateOnly(relDate!!)}", 12.5f, pal.muted))
            }
            tabBox.addView(head)
            tabBox.addView(Ui.spacer(this, 8))
            val card = Ui.card(this, pal)
            card.setPadding(dp(14), dp(12), dp(14), dp(12))
            val body = (relBody ?: "").trim()
            card.addView(Ui.label(this, if (body.isEmpty()) "这个版本没有填写发行说明。" else (if (body.length > 4000) body.substring(0, 4000) + "\n…" else body), 13f, pal.text2))
            tabBox.addView(card)
            val more = Ui.label(this, "在 GitHub 打开发布页 ↗", 13f, pal.accent)
            more.setPadding(0, dp(4), 0, dp(4))
            more.setOnClickListener { Net.openExternal(this, app.url + "/releases") }
            tabBox.addView(more)
        } else if (relLoading) {
            tabBox.addView(Ui.label(this, "正在获取最新发行说明…", 13f, pal.muted))
        } else {
            tabBox.addView(Ui.label(this, "获取发行说明失败：${relErr ?: "未知错误"}", 13f, pal.muted))
            val retry = Ui.button(this, "重试", 13f, pal.accent, pal.accentSoft, 9f, 14, 7)
            retry.setOnClickListener {
                relLoading = true; relErr = null
                renderTab()
                fetchRelease()
            }
            tabBox.addView(retry)
            val more = Ui.label(this, "在 GitHub 打开发布页 ↗", 13f, pal.accent)
            more.setPadding(0, dp(10), 0, dp(4))
            more.setOnClickListener { Net.openExternal(this, app.url + "/releases") }
            tabBox.addView(more)
        }
    }

    fun fetchReadme() {
        val full = app.fullName
        val token = store.ghToken
        Thread {
            var text: String? = null
            var err: String? = null
            try {
                val headers = mutableMapOf("Accept" to "application/vnd.github.raw")
                if (token.isNotEmpty()) headers["Authorization"] = "Bearer $token"
                try {
                    text = Net.getString("https://api.github.com/repos/$full/readme", 25000, headers)
                } catch (e: Exception) {
                    err = e.message
                }
                if (text == null) {
                    try {
                        text = Net.getString("https://raw.githubusercontent.com/$full/HEAD/README.md", 25000)
                    } catch (e: Exception) {
                        err = e.message
                    }
                }
                if (text == null) {
                    try {
                        text = Net.getString(Net.mirrorUrl(Net.MIRROR, "https://raw.githubusercontent.com/$full/HEAD/README.md"), 30000)
                    } catch (e: Exception) {
                        err = e.message
                    }
                }
            } catch (e: Exception) {
                err = e.message
            }
            runOnUiThread {
                readmeLoading = false
                readme = text
                readmeErr = err
                if (tab == 0) renderTab()
            }
        }.start()
    }

    fun fetchRelease() {
        val full = app.fullName
        val token = store.ghToken
        Thread {
            var tag: String? = null
            var date: String? = null
            var body: String? = null
            var err: String? = null
            try {
                val headers = mutableMapOf("Accept" to "application/vnd.github+json")
                if (token.isNotEmpty()) headers["Authorization"] = "Bearer $token"
                try {
                    val s = Net.getString("https://api.github.com/repos/$full/releases/latest", 25000, headers)
                    val v = org.json.JSONObject(s)
                    tag = v.optString("tag_name").ifEmpty { v.optString("name") }
                    date = v.optString("published_at")
                    body = v.optString("body")
                } catch (e: Exception) {
                    err = e.message
                }
                if (tag == null) {
                    try {
                        val xml = Net.getString("https://github.com/$full/releases.atom", 25000, mapOf("Accept" to "application/atom+xml"))
                        val a = xml.indexOf("<entry")
                        if (a >= 0) {
                            val entry = xml.substring(a)
                            val t = tagText(entry, "title")
                            val u = tagText(entry, "updated")
                            val c = tagText(entry, "content")
                            if (t.isNotEmpty() || c.isNotEmpty()) {
                                tag = t
                                date = u
                                body = cleanReadme(xmlUnescape(xmlUnescape(c)))
                                err = null
                            }
                        }
                    } catch (_: Exception) {}
                }
            } catch (e: Exception) {
                err = e.message
            }
            runOnUiThread {
                relLoading = false
                relTag = tag
                relDate = date
                relBody = body
                relErr = err
                if (tab == 1) renderTab()
            }
        }.start()
    }

    fun startDownload() {
        val d = app.dl(platform)
        if (d == null) {
            val web = app.webUrl()
            if (web != null) {
                Net.openExternal(this, web)
                w.toast("已用系统浏览器打开 Web 版")
            } else w.toast("这个平台没有可下载的安装包")
            return
        }
        val id = store.nextId()
        val job = Job(
            id, app.fullName, app.title, d.url, d.name, d.size, store.downloadDir,
            if (store.useMirror) store.mirrorPrefix else null, store.ghToken.ifEmpty { null }, app.version,
        )
        Downloads.start(applicationContext, job)
        w.toast("已开始下载 · ${d.name}（在「我的 → 下载中心」查看）")
    }

    companion object {
        fun xmlUnescape(s: String): String {
            var out = s
            for ((a, b) in listOf("&lt;" to "<", "&gt;" to ">", "&quot;" to "\"", "&#39;" to "'", "&#x27;" to "'", "&apos;" to "'", "&nbsp;" to " ", "&amp;" to "&")) out = out.replace(a, b)
            return out
        }
        fun tagText(block: String, tag: String): String {
            val open = "<$tag"
            val a = block.indexOf(open)
            if (a < 0) return ""
            val gt = block.indexOf('>', a)
            if (gt < 0) return ""
            val close = "</$tag>"
            val b = block.indexOf(close, gt)
            if (b < 0) return ""
            return xmlUnescape(block.substring(gt + 1, b).trim())
        }

        fun stripMdImages(s: String): String {
            val out = StringBuilder()
            var rest = s
            while (true) {
                val i = rest.indexOf("![")
                if (i < 0) break
                out.append(rest, 0, i)
                val after = rest.substring(i + 2)
                val close = after.indexOf(']')
                if (close >= 0) {
                    val tail = after.substring(close + 1)
                    if (tail.startsWith("(")) {
                        val paren = tail.indexOf(')')
                        if (paren > 0) {
                            rest = tail.substring(paren + 1)
                            continue
                        }
                    }
                }
                out.append("![")
                rest = after
            }
            out.append(rest)
            return out.toString()
        }
        fun stripMdLinks(s: String): String {
            val out = StringBuilder()
            var rest = s
            while (true) {
                val i = rest.indexOf('[')
                if (i < 0) break
                out.append(rest, 0, i)
                val after = rest.substring(i + 1)
                val close = after.indexOf(']')
                if (close >= 0) {
                    val tail = after.substring(close + 1)
                    if (tail.startsWith("(")) {
                        val paren = tail.indexOf(')')
                        if (paren > 0) {
                            out.append(after.substring(0, close).trim())
                            rest = tail.substring(paren + 1)
                            continue
                        }
                    }
                }
                out.append('[')
                rest = after
            }
            out.append(rest)
            return out.toString()
        }
        fun stripHtml(s: String): String {
            val out = StringBuilder()
            var i = 0
            while (i < s.length) {
                val c = s[i]
                if (c == '<') {
                    val end = s.indexOf('>', i + 1)
                    if (end > i && end - i < 1500) {
                        val tag = s.substring(i + 1, end).lowercase().trim().trimStart('/')
                        if (tag.startsWith("br") || tag.startsWith("p") || tag.startsWith("div") || tag.startsWith("h1") || tag.startsWith("h2") || tag.startsWith("h3") || tag.startsWith("li") || tag.startsWith("tr") || tag.startsWith("hr")) out.append('\n')
                        i = end + 1
                        continue
                    }
                }
                out.append(c)
                i++
            }
            return out.toString()
        }
        fun cleanReadme(raw: String): String {
            val out = StringBuilder()
            for (rawLine in raw.lines()) {
                var l = rawLine.trimEnd()
                // HTML 注释
                while (true) {
                    val a = l.indexOf("<!--"); val b = l.indexOf("-->")
                    if (a >= 0 && b > a) l = l.removeRange(a, b + 3) else break
                }
                l = stripMdImages(l)
                l = stripMdLinks(l)
                l = stripHtml(l)
                var t = l.trimStart()
                if (t.startsWith("```")) continue
                if (t.isNotEmpty() && t.all { it == '-' || it == '=' || it == '*' || it == '_' || it == ' ' }) continue
                if (t.startsWith("|") && t.all { it == '|' || it == '-' || it == ':' || it == ' ' }) continue
                var line = t
                var h = 0
                while (h < line.length && line[h] == '#') h++
                if (h > 0 && h < line.length && line[h] == ' ') {
                    line = "【${line.substring(h).trim()}】"
                } else if (line.startsWith("> ")) {
                    line = line.substring(2).trim()
                }
                line = line.replace("**", "").replace("__", "").replace("`", "")
                if (line.startsWith("|") && line.endsWith("|") && line.length > 1) {
                    line = line.trim('|').split('|').map { it.trim() }.filter { it.isNotEmpty() }.joinToString("  ·  ")
                }
                out.append(line.trimEnd()).append('\n')
            }
            // 压缩连续空行
            val res = StringBuilder()
            var blanks = 0
            for (line in out.lines()) {
                if (line.trim().isEmpty()) {
                    blanks++
                    if (blanks > 1) continue
                } else blanks = 0
                res.append(line).append('\n')
            }
            return res.toString().trim()
        }
    }
}