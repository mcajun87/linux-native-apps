package app.jithub.android

import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.text.Editable
import android.text.TextWatcher
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import java.io.File

private var dlBox: LinearLayout? = null
private var dlTickerRunning = false

fun MainActivity.buildMine() {
    val col = pageColumn()
    col.addView(w.pageHeader("我的", "收藏、下载、软件库与设置"))

    // 快捷入口
    val quick = listOf(
        QuickEntry("sparkle", "AI 助手", "内置本地助手 · 可选在线模型", AssistantActivity::class.java),
        QuickEntry("swap", "开源替代", "13 个用途场景 · 替代商业软件的开源方案", AltsActivity::class.java),
        QuickEntry("book", "每月精选", "HelloGitHub 月刊 · 24 期", MonthlyActivity::class.java),
    )
    for ((ic, title, sub, cls) in quick) {
        val card = Ui.hbox(this)
        card.setPadding(dp(14), dp(11), dp(14), dp(11))
        card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
        card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(8) }
        val icBox = FrameLayout(this)
        icBox.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
        icBox.background = Ui.rounded(this, pal.accentSoft, 11f)
        val iv = IconView(this, ic, pal.accent, 20f)
        iv.layoutParams = FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER)
        icBox.addView(iv)
        card.addView(icBox)
        card.addView(Ui.hspace(this, 12))
        val c = Ui.vbox(this)
        c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        c.addView(Ui.label(this, title, 15f, pal.text, true))
        c.addView(Ui.label(this, sub, 12f, pal.muted))
        card.addView(c)
        card.addView(IconView(this, "next", pal.muted, 18f))
        card.setOnClickListener { startActivity(Intent(this, cls)) }
        col.addView(card)
    }

    // ---------- 我的收藏 ----------
    val favs = store.favorites().mapNotNull { Repo.find(it) }
    col.addView(w.sectionTitle("我的收藏", "${favs.size} 个应用"))
    if (favs.isEmpty()) {
        col.addView(Ui.card(this, pal).apply {
            addView(Ui.label(this@buildMine, "还没有收藏任何应用。在应用详情页点右上角「收藏」，就会出现在这里。", 13.5f, pal.text2))
        })
    } else {
        for (a in favs) col.addView(w.appCard(a) { openDetail(a.fullName) })
    }

    // ---------- 下载中心 ----------
    col.addView(w.sectionTitle("下载中心", action = "打开目录") {
        val dir = File(store.downloadDir)
        if (!dir.exists()) dir.mkdirs()
        w.toast("下载目录：${dir.absolutePath}")
    })
    val box = Ui.vbox(this)
    dlBox = box
    col.addView(box)
    refreshDownloadsBox()
    startDlTicker()

    // ---------- 软件库 ----------
    col.addView(w.sectionTitle("软件库", "下载记录与本机已安装应用"))
    val libBox = Ui.vbox(this)
    col.addView(libBox)
    buildLibrary(libBox)

    // ---------- 设置 ----------
    col.addView(w.sectionTitle("设置"))
    buildSettings(col)

    col.addView(Ui.spacer(this, 20))
    col.addView(Ui.label(this, "Jithub 0.5.0 原生 Android 版 · Kotlin + Android Framework 视图（不含 WebView / AndroidX / Compose）\n按上游 Jensen-AI-dot/Jithub 的数据与界面语义重做；目录数据 CC/各项目 MIT 等，图标版权归各项目所有。", 11.5f, pal.muted))
    col.addView(Ui.spacer(this, 8))
    val links = Ui.hbox(this)
    val l1 = Ui.button(this, "上游项目 ↗", 12.5f, pal.text2, pal.card, 10f, 12, 7, false, pal.border)
    l1.setOnClickListener { Net.openExternal(this, "https://github.com/Jensen-AI-dot/Jithub") }
    links.addView(l1)
    links.addView(Ui.hspace(this, 8))
    val l2 = Ui.button(this, "HelloGitHub ↗", 12.5f, pal.text2, pal.card, 10f, 12, 7, false, pal.border)
    l2.setOnClickListener { Net.openExternal(this, "https://github.com/521xueweihan/HelloGitHub") }
    links.addView(l2)
    links.addView(Ui.hspace(this, 8))
    val l3 = Ui.button(this, "重置目录缓存", 12.5f, pal.text2, pal.card, 10f, 12, 7, false, pal.border)
    l3.setOnClickListener {
        File(filesDir, "catalog.json").delete()
        Repo.load(this, force = true)
        w.toast("已恢复为内置目录")
        renderCurrent()
    }
    links.addView(l3)
    col.addView(links)

    val sv = scrollPage()
    sv.addView(col)
    content.removeAllViews()
    content.addView(sv)
}

fun MainActivity.startDlTicker() {
    if (dlTickerRunning) return
    dlTickerRunning = true
    val r = object : Runnable {
        override fun run() {
            if (isFinishing) { dlTickerRunning = false; return }
            if (tab == MainActivity.TABS_MINE && query.isEmpty()) refreshDownloadsBox()
            handler.postDelayed(this, 500)
        }
    }
    handler.postDelayed(r, 500)
}

fun MainActivity.refreshDownloadsBox() {
    val box = dlBox ?: return
    if (box.parent == null) return
    val list = Downloads.snapshot()
    box.removeAllViews()
    if (list.isEmpty()) {
        val card = Ui.card(this, pal)
        card.addView(Ui.label(this, "没有下载任务", 15f, pal.text, true))
        val s = Ui.label(this, "在应用详情页选择 Android 平台后点「下载文件」，任务会显示在这里，支持暂停与断点续传。", 12.5f, pal.text2)
        s.setPadding(0, dp(3), 0, 0)
        card.addView(s)
        box.addView(card)
        return
    }
    for (t in list) box.addView(transferCard(t))
}

fun MainActivity.transferCard(t: Transfer): View {
    val card = Ui.vbox(this)
    card.setPadding(dp(14), dp(12), dp(14), dp(12))
    card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
    card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(8) }
    card.addView(Ui.label(this, "${t.title} · ${t.name}", 13.5f, pal.text, true))
    val (statusText, color) = when (t.status) {
        "downloading" -> (if (t.size > 0) "下载中 · ${Repo.bytes(t.done)} / ${Repo.bytes(t.size)}" else "下载中 · ${Repo.bytes(t.done)}") to pal.accent
        "queued" -> "排队中…" to pal.muted
        "paused" -> "已暂停 · ${Repo.bytes(t.done)} / ${Repo.bytes(t.size)}" to pal.warn
        "complete" -> "已完成 · ${Repo.bytes(t.done)}${if (t.message.contains("镜像")) "（镜像）" else ""}" to pal.green
        "failed" -> "下载失败 · ${t.message.ifEmpty { "未知错误" }}" to pal.red
        "cancelled" -> "已取消" to pal.muted
        else -> t.status to pal.muted
    }
    val st = Ui.label(this, statusText, 12.5f, color)
    st.setPadding(0, dp(4), 0, dp(6))
    card.addView(st)
    // 进度条
    val pb = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal)
    pb.max = 1000
    val frac = if (t.status == "complete") 1f else if (t.size > 0) (t.done.toFloat() / t.size).coerceIn(0f, 1f) else 0f
    pb.progress = (frac * 1000).toInt()
    pb.progressTintList = android.content.res.ColorStateList.valueOf(if (t.status == "paused") pal.warn else if (t.status == "failed") pal.red else if (t.status == "complete") pal.green else pal.accent)
    pb.progressBackgroundTintList = android.content.res.ColorStateList.valueOf(pal.card2)
    pb.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(8))
    card.addView(pb)
    card.addView(Ui.spacer(this, 8))
    val btns = Ui.hbox(this)
    fun addBtn(text: String, fg: Int, bg: Int, border: Int = 0, onClick: () -> Unit) {
        val b = Ui.button(this, text, 12.5f, fg, bg, 9f, 12, 7, true, border)
        b.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
        b.setOnClickListener { onClick() }
        btns.addView(b)
    }
    when (t.status) {
        "downloading", "queued" -> {
            addBtn("暂停", pal.accent, pal.accentSoft) { Downloads.pause(this, t.id) }
            addBtn("取消", pal.red, mix(pal.card, pal.red, 0.12f)) { Downloads.cancel(this, t.id) }
        }
        "paused", "failed", "cancelled" -> {
            addBtn(if (t.status == "failed") "重试" else "继续", pal.accent, pal.accentSoft) { resumeTask(t) }
            addBtn("移除", pal.text2, pal.card2, pal.border) { Downloads.remove(this, t.id); refreshDownloadsBox() }
        }
        "complete" -> {
            addBtn("打开 / 安装", Color.WHITE, pal.accent) { Net.openFile(this, t.path) }
            addBtn("移除记录", pal.text2, pal.card2, pal.border) { Downloads.remove(this, t.id); refreshDownloadsBox() }
        }
        else -> addBtn("移除", pal.text2, pal.card2, pal.border) { Downloads.remove(this, t.id); refreshDownloadsBox() }
    }
    card.addView(btns)
    if (t.status == "complete") {
        val p = Ui.label(this, t.path, 11f, pal.muted)
        p.setPadding(0, dp(6), 0, 0)
        p.maxLines = 2
        card.addView(p)
    }
    return card
}

fun MainActivity.resumeTask(t: Transfer) {
    val s = store
    Downloads.start(
        this,
        Job(
            t.id, t.repo, t.title, t.url, t.name, t.size, File(t.path).parent ?: s.downloadDir,
            if (s.useMirror) s.mirrorPrefix else null, s.ghToken.ifEmpty { null }, t.tag,
        )
    )
}

// ======================= 软件库 =======================
private var libTab = 0

fun MainActivity.buildLibrary(box: LinearLayout) {
    box.removeAllViews()
    val chips = Ui.hbox(this)
    fun chip(text: String, active: Boolean, onClick: () -> Unit): TextView {
        val c = Ui.button(this, text, 12.5f, if (active) Color.WHITE else pal.text2, if (active) pal.accent else pal.card, 16f, 13, 7, active, if (active) 0 else pal.border)
        c.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
        c.setOnClickListener { onClick() }
        return c
    }
    chips.addView(chip("下载记录", libTab == 0) { libTab = 0; buildLibrary(box) })
    chips.addView(chip("本机已安装应用", libTab == 1) { libTab = 1; buildLibrary(box) })
    box.addView(chips)
    box.addView(Ui.spacer(this, 8))
    if (libTab == 0) {
        val done = Downloads.snapshot().filter { it.status == "complete" }
        if (done.isEmpty()) {
            box.addView(Ui.card(this, pal).apply {
                addView(Ui.label(this@buildLibrary, "还没有下载完成的文件。下载完成后会记录在这里，可直接打开或安装 APK。", 13.5f, pal.text2))
            })
        } else {
            for (t in done) {
                val card = Ui.vbox(this)
                card.setPadding(dp(14), dp(11), dp(14), dp(11))
                card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
                card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(8) }
                card.addView(Ui.label(this, "${t.title} · ${t.repo}", 14f, pal.text, true))
                val exists = File(t.path).exists()
                card.addView(Ui.label(this, "${t.name} · ${Repo.bytes(t.done)} · ${Repo.dateCn(java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", java.util.Locale.US).format(java.util.Date(t.created * 1000)))}", 12f, pal.muted))
                val p = Ui.label(this, t.path + if (exists) "" else "（文件已不存在）", 11f, if (exists) pal.muted else pal.red)
                p.setPadding(0, dp(2), 0, dp(6))
                card.addView(p)
                val row = Ui.hbox(this)
                val open = Ui.button(this, "打开 / 安装", 12.5f, pal.accent, pal.accentSoft, 9f, 12, 7)
                open.setOnClickListener { Net.openFile(this, t.path) }
                row.addView(open)
                row.addView(Ui.hspace(this, 8))
                val rm = Ui.button(this, "移除记录", 12.5f, pal.text2, pal.card2, 9f, 12, 7, false, pal.border)
                rm.setOnClickListener { Downloads.remove(this, t.id); buildLibrary(box) }
                row.addView(rm)
                card.addView(row)
                box.addView(card)
            }
        }
        return
    }
    // 本机已安装应用
    val loading = Ui.label(this, "正在读取已安装应用…", 13f, pal.muted)
    box.addView(loading)
    Thread {
        val pm = packageManager
        val main = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val activities = try { pm.queryIntentActivities(main, 0) } catch (_: Exception) { emptyList() }
        val seen = HashSet<String>()
        val list = ArrayList<Triple<String, String, android.graphics.drawable.Drawable?>>()
        for (ri in activities) {
            val pkg = ri.activityInfo.packageName
            if (!seen.add(pkg)) continue
            try {
                val info = pm.getApplicationInfo(pkg, 0)
                val label = pm.getApplicationLabel(info).toString()
                val icon = pm.getApplicationIcon(info)
                list.add(Triple(label, pkg, icon))
            } catch (_: Exception) {}
        }
        list.sortBy { it.first.lowercase() }
        runOnUiThread {
            loading.visibility = View.GONE
            val cnt = Ui.label(this, "共 ${list.size} 个可启动应用", 12f, pal.muted)
            cnt.setPadding(0, 0, 0, dp(6))
            box.addView(cnt)
            for ((label, pkg, icon) in list.take(150)) {
                val row = Ui.hbox(this)
                row.setPadding(dp(10), dp(7), dp(10), dp(7))
                row.background = Ui.rounded(this, pal.card, 12f, pal.border, 1f)
                row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(6) }
                val iv = ImageView(this)
                iv.layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
                if (icon != null) iv.setImageDrawable(icon)
                row.addView(iv)
                row.addView(Ui.hspace(this, 10))
                val c = Ui.vbox(this)
                c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                c.addView(Ui.label(this, label, 14f, pal.text, true))
                c.addView(Ui.label(this, pkg, 11.5f, pal.muted))
                row.addView(c)
                row.setOnClickListener {
                    val li = pm.getLaunchIntentForPackage(pkg)
                    if (li != null) try { startActivity(li) } catch (_: Exception) {}
                }
                box.addView(row)
            }
            if (list.size > 150) box.addView(Ui.label(this, "仅显示前 150 个应用", 12f, pal.muted))
        }
    }.start()
}

// ======================= 设置 =======================
fun MainActivity.settingsField(hint: String, value: String, password: Boolean = false, onChanged: (String) -> Unit): EditText {
    val et = EditText(this)
    et.hint = hint
    et.setText(value)
    et.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
    et.setTextColor(pal.text)
    et.setHintTextColor(pal.muted)
    et.background = Ui.rounded(this, pal.card2, 9f, pal.border, 1f)
    et.setPadding(dp(11), dp(8), dp(11), dp(8))
    et.isSingleLine = true
    et.inputType = if (password) android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD else android.text.InputType.TYPE_CLASS_TEXT
    et.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(4); bottomMargin = dp(8) }
    et.addTextChangedListener(object : TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
        override fun afterTextChanged(s: Editable?) { onChanged(s?.toString() ?: "") }
    })
    return et
}

fun MainActivity.buildSettings(col: LinearLayout) {
    // ---- 外观 ----
    val look = Ui.card(this, pal)
    look.addView(Ui.label(this, "外观", 15.5f, pal.text, true))
    val themeRow = Ui.hbox(this)
    themeRow.setPadding(0, dp(8), 0, 0)
    for ((valName, label) in listOf("system" to "跟随系统", "light" to "浅色", "dark" to "深色")) {
        val active = store.theme == valName
        val b = Ui.button(this, label, 13f, if (active) Color.WHITE else pal.text2, if (active) pal.accent else pal.card, 17f, 16, 7, active, if (active) 0 else pal.border)
        b.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
        b.setOnClickListener {
            store.theme = valName
            intent.putExtra("tab", MainActivity.TABS_MINE)
            recreate()
        }
        themeRow.addView(b)
    }
    look.addView(themeRow)
    col.addView(look)

    // ---- 下载 ----
    val dl = Ui.card(this, pal)
    dl.addView(Ui.label(this, "下载", 15.5f, pal.text, true))
    dl.addView(Ui.label(this, "下载目录（应用专属目录，无需存储权限；APK 下载后点「打开 / 安装」即可安装）", 12f, pal.muted).apply { setPadding(0, dp(4), 0, 0) })
    dl.addView(settingsField("下载目录", store.downloadDir) { store.downloadDir = it.ifBlank { store.defaultDownloadDir() } })
    val mirrorRow = Ui.hbox(this)
    val cb = android.widget.CheckBox(this)
    cb.text = "镜像加速（GitHub 下载地址前拼接镜像前缀，失败自动回退直连）"
    cb.textSize = 13f
    cb.setTextColor(pal.text2)
    cb.isChecked = store.useMirror
    cb.buttonTintList = android.content.res.ColorStateList.valueOf(pal.accent)
    cb.setOnCheckedChangeListener { _, checked -> store.useMirror = checked }
    mirrorRow.addView(cb)
    dl.addView(mirrorRow)
    dl.addView(settingsField("镜像前缀", store.mirrorPrefix) { store.mirrorPrefix = it })
    col.addView(dl)

    // ---- GitHub ----
    val gh = Ui.card(this, pal)
    gh.addView(Ui.label(this, "GitHub", 15.5f, pal.text, true))
    gh.addView(Ui.label(this, "访问令牌 Token（可选）：填写后读取 README、更新日志时可提高 GitHub API 限额；只保存在本机。", 12f, pal.muted).apply { setPadding(0, dp(4), 0, 4) })
    gh.addView(settingsField("可选：ghp_… 或 github_pat_…", store.ghToken, true) { store.ghToken = it })
    col.addView(gh)

    // ---- AI 助手 ----
    val ai = Ui.card(this, pal)
    ai.addView(Ui.label(this, "AI 助手", 15.5f, pal.text, true))
    ai.addView(Ui.label(this, "任意 OpenAI 兼容的 /chat/completions 接口：OpenAI、DeepSeek、硅基流动、Ollama（http://10.0.2.2:11434/v1）等。Key 留空时使用内置本地助手。", 12f, pal.muted).apply { setPadding(0, dp(4), 0, 4) })
    ai.addView(Ui.label(this, "API 地址", 12.5f, pal.text2))
    ai.addView(settingsField("https://api.openai.com/v1", store.aiBase) { store.aiBase = it })
    ai.addView(Ui.label(this, "API Key", 12.5f, pal.text2))
    ai.addView(settingsField("留空则使用内置本地助手", store.aiKey, true) { store.aiKey = it })
    ai.addView(Ui.label(this, "模型", 12.5f, pal.text2))
    ai.addView(settingsField("gpt-4o-mini / deepseek-chat / …", store.aiModel) { store.aiModel = it })
    col.addView(ai)
}