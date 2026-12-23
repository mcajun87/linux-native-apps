package com.doubao.desktop

import android.app.Activity
import android.app.Dialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.UUID
import kotlin.concurrent.thread

class MainActivity : Activity() {
    companion object {
        const val PREFS = "doubao_native_prefs"
        const val VERSION = "4.0.0"
    }

    private lateinit var prefs: SharedPreferences
    private lateinit var fReg: Typeface
    private lateinit var fBold: Typeface
    private val uiHandler = Handler(Looper.getMainLooper())

    // palette
    private var dark = false
    private var accent = Color.parseColor("#3B6EF6")
    private var soft = Color.parseColor("#E7EEFF")
    private var bg = Color.parseColor("#F6F6F8")
    private var card = Color.WHITE
    private var text = Color.parseColor("#151518")
    private var muted = Color.parseColor("#73737D")
    private var stroke = Color.parseColor("#E8E8EE")
    private var green = Color.parseColor("#2DBE60")
    private var red = Color.parseColor("#E5484D")
    private var fontScale = 1f
    private var bgStyle = "default"

    // state
    private var page = "chat"
    private var drawerOpen = false
    private var drawerExpanded = false
    private var currentId = ""
    private val sessions = ArrayList<Session>()
    private val projects = ArrayList<Project>()
    private val memories = ArrayList<String>()
    private var draftText = ""
    private var autoRead = false
    private var followBehavior = "引导"
    private var enterBehavior = "换行"
    private var minorMode = false
    private var showRelated = true
    private var customInstruction = ""
    private var defaultMode = "chat"
    private var defaultModelIdx = 0
    private var defaultReasoningIdx = 2
    private var defaultPermissionIdx = 2
    private var launchNewChat = false
    private var nickname = "秉烛夜游"
    private var avatarColor = Color.parseColor("#3B6EF6")

    // network
    private var currentConn: HttpURLConnection? = null
    private var requestSeq = 0
    private var sending = false
    private var sendSessionId = ""
    private val pendingPrompts = ArrayDeque<String>()

    // views
    private lateinit var root: FrameLayout
    private lateinit var mainCol: LinearLayout
    private lateinit var topBar: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var content: LinearLayout
    private lateinit var bottomHost: FrameLayout
    private lateinit var drawerOverlay: FrameLayout
    private lateinit var drawerPanel: LinearLayout
    private var inputEdit: EditText? = null
    private var sendBtn: FrameLayout? = null
    private var drawerY = 0
    private var activeSheet: Dialog? = null

    // tts
    private var tts: TextToSpeech? = null
    private var ttsReady = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        fReg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrDefault(Typeface.DEFAULT)
        fBold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrDefault(Typeface.DEFAULT_BOLD)
        loadPreferences()
        loadData()
        if (sessions.isEmpty() || prefs.getBoolean("launch_new_chat", false)) newSession(renderNow = false)
        if (sessions.none { it.id == currentId && !it.archived }) {
            currentId = (sessions.filter { !it.archived }.maxByOrNull { it.updatedAt } ?: sessions.maxByOrNull { it.updatedAt })?.id ?: ""
        }
        root = FrameLayout(this)
        root.setBackgroundColor(bg)
        setContentView(root)
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = window.decorView.systemUiVisibility or View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        }
        root.setOnApplyWindowInsetsListener { v, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            } else {
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            }
            insets
        }
        root.requestApplyInsets()
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT) { handleBack() }
        }
        buildShell()
        initTts()
        renderAll(false)
    }

    override fun onDestroy() {
        requestSeq++
        runCatching { currentConn?.disconnect() }
        runCatching { tts?.stop(); tts?.shutdown() }
        saveSessions()
        super.onDestroy()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() { handleBack() }

    private fun handleBack() {
        if (drawerOpen) { closeDrawer(); return }
        if (page != "chat") { page = "chat"; renderAll(false); return }
        finish()
    }

    // ---------------- data / prefs ----------------

    private fun loadPreferences() {
        val systemDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        dark = when (prefs.getString("theme", "system")) {
            "dark" -> true
            "light" -> false
            else -> systemDark
        }
        bgStyle = prefs.getString("bg_style", "default") ?: "default"
        fontScale = prefs.getFloat("font_scale", 1f).coerceIn(0.85f, 1.35f)
        defaultModelIdx = prefs.getInt("default_model", prefs.getInt("model", 0)).coerceIn(0, MODEL_LIST.lastIndex)
        defaultReasoningIdx = prefs.getInt("default_reasoning", 2).coerceIn(0, REASON_LEVELS.lastIndex)
        defaultPermissionIdx = prefs.getInt("default_permission", 2).coerceIn(0, PERMISSION_LIST.lastIndex)
        defaultMode = prefs.getString("default_mode", "chat") ?: "chat"
        followBehavior = prefs.getString("follow_behavior", "引导") ?: "引导"
        enterBehavior = prefs.getString("enter_behavior", "换行") ?: "换行"
        minorMode = prefs.getBoolean("minor_mode", false)
        showRelated = prefs.getBoolean("show_related", true)
        customInstruction = prefs.getString("custom_instruction", "") ?: ""
        launchNewChat = prefs.getBoolean("launch_new_chat", false)
        autoRead = prefs.getBoolean("auto_read", false)
        nickname = prefs.getString("nickname", "秉烛夜游") ?: "秉烛夜游"
        avatarColor = prefs.getInt("avatar_color", Color.parseColor("#3B6EF6"))
    }

    private fun savePreferences() {
        prefs.edit()
            .putInt("default_model", defaultModelIdx)
            .putInt("default_reasoning", defaultReasoningIdx)
            .putInt("default_permission", defaultPermissionIdx)
            .putString("default_mode", defaultMode)
            .putString("follow_behavior", followBehavior)
            .putString("enter_behavior", enterBehavior)
            .putBoolean("minor_mode", minorMode)
            .putBoolean("show_related", showRelated)
            .putBoolean("launch_new_chat", launchNewChat)
            .putBoolean("auto_read", autoRead)
            .putString("nickname", nickname)
            .putInt("avatar_color", avatarColor)
            .apply()
    }

    private fun loadData() {
        sessions.clear()
        val raw = prefs.getString("sessions_v4", "") ?: ""
        if (raw.isNotBlank()) runCatching {
            val arr = JSONArray(raw)
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                val s = Session(o.optString("id"), o.optString("title", "新对话"), o.optLong("createdAt", System.currentTimeMillis()), o.optLong("updatedAt", System.currentTimeMillis()))
                s.modelIdx = o.optInt("modelIdx", defaultModelIdx).coerceIn(0, MODEL_LIST.lastIndex)
                s.reasoningIdx = o.optInt("reasoningIdx", defaultReasoningIdx).coerceIn(0, REASON_LEVELS.lastIndex)
                s.permissionIdx = o.optInt("permissionIdx", defaultPermissionIdx).coerceIn(0, PERMISSION_LIST.lastIndex)
                s.mode = o.optString("mode", defaultMode)
                s.projectId = o.optString("projectId", "")
                s.skill = o.optString("skill", "")
                s.archived = o.optBoolean("archived", false)
                val ma = o.optJSONArray("msgs") ?: JSONArray()
                for (j in 0 until ma.length()) {
                    val m = ma.getJSONObject(j)
                    s.msgs.add(Message(m.optString("role", "assistant"), m.optString("content", ""), m.optLong("ts", System.currentTimeMillis()), m.optLong("elapsedMs", 0), m.optBoolean("error", false), m.optInt("rating", 0)))
                }
                sessions.add(s)
            }
        }
        if (sessions.isEmpty()) {
            val legacy = prefs.getString("messages", "") ?: ""
            if (legacy.isNotBlank()) runCatching {
                val arr = JSONArray(legacy)
                if (arr.length() > 0) {
                    val s = Session("s_" + UUID.randomUUID().toString().take(8), "工作对话")
                    s.modelIdx = defaultModelIdx; s.reasoningIdx = defaultReasoningIdx; s.permissionIdx = defaultPermissionIdx; s.mode = defaultMode
                    for (i in 0 until arr.length()) {
                        val o = arr.getJSONObject(i)
                        s.msgs.add(Message(o.optString("role", "assistant"), o.optString("content", "")))
                    }
                    sessions.add(s)
                    currentId = s.id
                    saveSessions()
                }
            }
        }
        currentId = prefs.getString("current_session", "") ?: ""
        if (sessions.none { it.id == currentId }) currentId = sessions.maxByOrNull { it.updatedAt }?.id ?: ""
        projects.clear()
        runCatching {
            val arr = JSONArray(prefs.getString("projects_v4", "[]") ?: "[]")
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                projects.add(Project(o.optString("id"), o.optString("name"), o.optString("desc", ""), o.optLong("createdAt", System.currentTimeMillis())))
            }
        }
        memories.clear()
        runCatching {
            val arr = JSONArray(prefs.getString("memories", "[]") ?: "[]")
            for (i in 0 until arr.length()) memories.add(arr.getString(i))
        }
    }

    private fun saveSessions() {
        val arr = JSONArray()
        for (s in sessions) {
            val o = JSONObject()
            o.put("id", s.id); o.put("title", s.title); o.put("createdAt", s.createdAt); o.put("updatedAt", s.updatedAt)
            o.put("modelIdx", s.modelIdx); o.put("reasoningIdx", s.reasoningIdx); o.put("permissionIdx", s.permissionIdx)
            o.put("mode", s.mode); o.put("projectId", s.projectId); o.put("skill", s.skill); o.put("archived", s.archived)
            val ma = JSONArray()
            for (m in s.msgs) {
                ma.put(JSONObject().put("role", m.role).put("content", m.content).put("ts", m.ts).put("elapsedMs", m.elapsedMs).put("error", m.error).put("rating", m.rating))
            }
            o.put("msgs", ma)
            arr.put(o)
        }
        prefs.edit().putString("sessions_v4", arr.toString()).putString("current_session", currentId).apply()
    }

    private fun saveProjects() {
        val arr = JSONArray()
        for (p in projects) arr.put(JSONObject().put("id", p.id).put("name", p.name).put("desc", p.desc).put("createdAt", p.createdAt))
        prefs.edit().putString("projects_v4", arr.toString()).apply()
    }

    private fun saveMemories() {
        val arr = JSONArray(); for (m in memories) arr.put(m)
        prefs.edit().putString("memories", arr.toString()).apply()
    }

    private fun currentSession(): Session? = sessions.firstOrNull { it.id == currentId }

    private fun newSession(mode: String? = null, title: String? = null, renderNow: Boolean = true) {
        val s = Session("s_" + UUID.randomUUID().toString().take(8), title ?: "新对话")
        s.mode = mode ?: defaultMode
        s.modelIdx = defaultModelIdx
        s.reasoningIdx = defaultReasoningIdx
        s.permissionIdx = defaultPermissionIdx
        sessions.add(0, s)
        currentId = s.id
        draftText = ""
        page = "chat"
        saveSessions()
        if (renderNow) renderAll(false)
    }

    private fun selectSession(s: Session) {
        currentId = s.id; draftText = ""; page = "chat"; saveSessions(); closeDrawer(); renderAll(false)
    }

    // ---------------- theme / widgets ----------------

    private fun colors() {
        val dyn = prefs.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= 31
        if (dyn) {
            accent = runCatching { getColor(if (dark) android.R.color.system_accent1_200 else android.R.color.system_accent1_500) }.getOrElse { Color.parseColor(if (dark) "#B39CFF" else "#3B6EF6") }
        } else {
            accent = Color.parseColor(if (dark) "#B39CFF" else "#3B6EF6")
        }
        soft = withAlpha(accent, if (dark) 0.24f else 0.12f)
        if (dark) {
            bg = Color.parseColor("#0F1014"); card = Color.parseColor("#1A1B20"); text = Color.parseColor("#F3F4F8"); muted = Color.parseColor("#9EA1AC"); stroke = Color.parseColor("#2C2E38")
        } else {
            bg = Color.parseColor("#F6F6F8"); card = Color.WHITE; text = Color.parseColor("#151518"); muted = Color.parseColor("#73737D"); stroke = Color.parseColor("#E8E8EE")
        }
        when (bgStyle) {
            "warm" -> if (dark) bg = Color.parseColor("#171410") else { bg = Color.parseColor("#FBF6EF"); card = Color.parseColor("#FFFDF9"); stroke = Color.parseColor("#EEE5D8") }
            "mint" -> if (dark) bg = Color.parseColor("#101714") else { bg = Color.parseColor("#F1F8F3"); card = Color.parseColor("#FCFFFD"); stroke = Color.parseColor("#DCEBE1") }
            "lavender" -> if (dark) bg = Color.parseColor("#131118") else { bg = Color.parseColor("#F5F3FA"); card = Color.parseColor("#FFFEFF"); stroke = Color.parseColor("#E5E0F0") }
        }
        green = Color.parseColor(if (dark) "#3DDC84" else "#2DBE60")
        red = Color.parseColor("#E5484D")
    }

    private fun applySystemBars() {
        window.statusBarColor = bg
        window.navigationBarColor = bg
        var vis = window.decorView.systemUiVisibility
        vis = if (!dark) vis or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR else vis and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()
        if (Build.VERSION.SDK_INT >= 26) vis = if (!dark) vis or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR else vis and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv()
        window.decorView.systemUiVisibility = vis
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()
    private fun withAlpha(c: Int, a: Float): Int = Color.argb((255 * a).toInt().coerceIn(0, 255), Color.red(c), Color.green(c), Color.blue(c))

    private fun round(c: Int, r: Int, sc: Int? = null, sw: Int = 1): GradientDrawable {
        val g = GradientDrawable(); g.cornerRadius = dp(r).toFloat(); g.setColor(c); if (sc != null) g.setStroke(dp(sw), sc); return g
    }

    private fun roundTop(c: Int, r: Int): GradientDrawable {
        val g = GradientDrawable(); val rr = dp(r).toFloat(); g.shape = GradientDrawable.RECTANGLE
        g.cornerRadii = floatArrayOf(rr, rr, rr, rr, 0f, 0f, 0f, 0f); g.setColor(c); return g
    }

    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView {
        val v = TextView(this); v.text = s; v.textSize = sz * fontScale; v.setTextColor(c); v.includeFontPadding = false
        v.setLineSpacing(dp(2).toFloat(), 1.12f); v.typeface = if (bold) fBold else fReg; return v
    }

    private fun rippleBg(): android.graphics.drawable.Drawable? {
        val a = obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackgroundBorderless)); val d = a.getDrawable(0); a.recycle(); return d
    }

    private fun iconBtn(glyph: String, tint: Int = text, sz: Int = 44, stroke: Float = 1.9f, fn: () -> Unit): FrameLayout {
        val f = FrameLayout(this); f.background = rippleBg(); f.isClickable = true; f.setOnClickListener { fn() }
        val g = GlyphView(this, glyph, tint, stroke); f.addView(g, FrameLayout.LayoutParams(dp(22), dp(22), Gravity.CENTER))
        f.layoutParams = LinearLayout.LayoutParams(dp(sz), dp(sz)); return f
    }

    private fun circleIconBtn(glyph: String, size: Int, fg: Int, bgColor: Int, fn: () -> Unit): FrameLayout {
        val f = FrameLayout(this); f.background = round(bgColor, 100); f.isClickable = true; f.setOnClickListener { fn() }
        val g = GlyphView(this, glyph, fg, 2.0f); f.addView(g, FrameLayout.LayoutParams(dp((size * 0.48f).toInt()), dp((size * 0.48f).toInt()), Gravity.CENTER))
        f.layoutParams = LinearLayout.LayoutParams(dp(size), dp(size)); return f
    }

    private fun chip(icon: String, label: String, selected: Boolean = false, fn: () -> Unit): LinearLayout {
        val l = LinearLayout(this); l.orientation = LinearLayout.HORIZONTAL; l.gravity = Gravity.CENTER_VERTICAL
        l.setPadding(dp(10), dp(6), dp(10), dp(6)); l.background = round(if (selected) soft else card, 100, if (selected) withAlpha(accent, .55f) else stroke); l.isClickable = true; l.setOnClickListener { fn() }
        val g = GlyphView(this, icon, accent, 2.0f); l.addView(g, LinearLayout.LayoutParams(dp(15), dp(15)))
        val t = tv(label, 12.5f, true, accent); t.setPadding(dp(5), 0, dp(2), 0); t.maxLines = 1; l.addView(t)
        val c = GlyphView(this, "chevronRight", accent, 2.0f); l.addView(c, LinearLayout.LayoutParams(dp(12), dp(12)))
        return l
    }

    private fun avatarView(size: Int): FrameLayout {
        val f = FrameLayout(this); f.background = round(avatarColor, 100)
        val ch = if (nickname.isNotBlank()) nickname.substring(0, 1) else "豆"
        val t = tv(ch, (size * 0.40f), true, Color.WHITE); t.gravity = Gravity.CENTER
        f.addView(t, FrameLayout.LayoutParams(-1, -1, Gravity.CENTER))
        f.layoutParams = LinearLayout.LayoutParams(dp(size), dp(size)); return f
    }

    private fun settingsIcon(glyph: String, color: Int, size: Int = 34): FrameLayout {
        val f = FrameLayout(this); f.background = round(color, 11)
        val g = GlyphView(this, glyph, Color.WHITE, 2.0f); f.addView(g, FrameLayout.LayoutParams(dp((size * 0.56f).toInt()), dp((size * 0.56f).toInt()), Gravity.CENTER))
        f.layoutParams = LinearLayout.LayoutParams(dp(size), dp(size)); return f
    }

    private fun dividerView(left: Int = 0): View {
        val v = View(this); v.setBackgroundColor(withAlpha(stroke, .85f))
        v.layoutParams = LinearLayout.LayoutParams(-1, dp(1)).apply { leftMargin = dp(left) }
        return v
    }

    private fun makeSwitch(checked: Boolean, onChange: (Boolean) -> Unit): Switch {
        val sw = Switch(this)
        sw.thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(Color.WHITE, Color.WHITE))
        sw.trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, stroke))
        sw.isChecked = checked
        sw.setOnCheckedChangeListener { _, v -> onChange(v) }
        return sw
    }

    // ---------------- shell ----------------

    private fun buildShell() {
        mainCol = LinearLayout(this); mainCol.orientation = LinearLayout.VERTICAL; mainCol.setBackgroundColor(bg)
        root.addView(mainCol, FrameLayout.LayoutParams(-1, -1))

        topBar = LinearLayout(this); topBar.orientation = LinearLayout.HORIZONTAL; topBar.gravity = Gravity.CENTER_VERTICAL
        topBar.setPadding(dp(6), dp(6), dp(6), dp(4))
        mainCol.addView(topBar, LinearLayout.LayoutParams(-1, dp(62)))

        scroll = ScrollView(this); scroll.isFillViewport = true; scroll.overScrollMode = View.OVER_SCROLL_NEVER
        content = LinearLayout(this); content.orientation = LinearLayout.VERTICAL
        content.setPadding(dp(14), dp(2), dp(14), dp(16))
        scroll.addView(content, ViewGroup.LayoutParams(-1, -2))
        mainCol.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f))

        bottomHost = FrameLayout(this); mainCol.addView(bottomHost, LinearLayout.LayoutParams(-1, -2))

        drawerOverlay = FrameLayout(this); drawerOverlay.visibility = View.GONE
        val dim = View(this); dim.setBackgroundColor(Color.parseColor("#66000000")); dim.isClickable = true; dim.setOnClickListener { closeDrawer() }
        drawerOverlay.addView(dim, FrameLayout.LayoutParams(-1, -1))

        val dm = resources.displayMetrics
        val panelWidth = (dm.widthPixels * 0.84f).toInt()
        drawerPanel = LinearLayout(this); drawerPanel.orientation = LinearLayout.VERTICAL; drawerPanel.setBackgroundColor(card)
        drawerPanel.elevation = dp(16).toFloat(); drawerPanel.isClickable = true
        drawerOverlay.addView(drawerPanel, FrameLayout.LayoutParams(panelWidth, -1, Gravity.START))
        root.addView(drawerOverlay, FrameLayout.LayoutParams(-1, -1))
    }

    private fun openDrawer() {
        renderDrawer()
        drawerOverlay.visibility = View.VISIBLE
        drawerPanel.translationX = drawerPanel.width.toFloat().let { if (it <= 0f) resources.displayMetrics.widthPixels.toFloat() else it }
        drawerPanel.animate().translationX(0f).setDuration(180).start()
        drawerOpen = true
    }

    private fun closeDrawer() {
        if (!drawerOpen && drawerOverlay.visibility != View.VISIBLE) return
        drawerOpen = false
        drawerPanel.animate().translationX(drawerPanel.width.toFloat()).setDuration(160).withEndAction { drawerOverlay.visibility = View.GONE }.start()
    }

    private fun renderAll(keepScroll: Boolean = false) {
        colors()
        if (::root.isInitialized) root.setBackgroundColor(bg)
        if (::mainCol.isInitialized) mainCol.setBackgroundColor(bg)
        if (::drawerPanel.isInitialized) drawerPanel.setBackgroundColor(card)
        val y = if (::scroll.isInitialized) scroll.scrollY else 0
        renderTopBar()
        renderContent()
        renderBottom()
        if (drawerOpen) renderDrawer()
        applySystemBars()
        if (::scroll.isInitialized) scroll.post { scroll.scrollTo(0, if (keepScroll) y else 0) }
    }

    private fun renderTopBar() {
        topBar.removeAllViews()
        if (page == "chat") {
            topBar.addView(iconBtn("menu") { openDrawer() })
            topBar.addView(iconBtn("edit") { newSession() })
            val s = currentSession()
            val center = LinearLayout(this); center.orientation = LinearLayout.VERTICAL; center.gravity = Gravity.CENTER_HORIZONTAL
            val title = tv(s?.title ?: "新对话", 17f, true); title.maxLines = 1; title.ellipsize = android.text.TextUtils.TruncateAt.END; title.gravity = Gravity.CENTER
            val sub = tv("AI 生成可能有误 注意核实", 10.5f, false, muted); sub.gravity = Gravity.CENTER
            center.addView(title); center.addView(sub)
            topBar.addView(center, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(2); rightMargin = dp(2) })
            topBar.addView(iconBtn("search") { showSearchDialog() })
            topBar.addView(iconBtn("moreV") { showCurrentSessionMenu() })
        } else {
            topBar.addView(iconBtn("menu") { openDrawer() })
            val title = tv("设置", 18f, true); title.gravity = Gravity.CENTER
            topBar.addView(title, LinearLayout.LayoutParams(0, -2, 1f))
            topBar.addView(iconBtn("moreV") { showSettingsMoreSheet() })
        }
    }

    private fun renderBottom() {
        bottomHost.removeAllViews()
        if (page != "chat") { bottomHost.visibility = View.GONE; inputEdit = null; sendBtn = null; return }
        val s = currentSession()
        if (s == null || s.archived) { bottomHost.visibility = View.GONE; return }
        bottomHost.visibility = View.VISIBLE
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL; wrap.setBackgroundColor(bg)
        wrap.setPadding(dp(10), dp(4), dp(10), dp(10))

        val chipScroll = HorizontalScrollView(this); chipScroll.isHorizontalScrollBarEnabled = false; chipScroll.overScrollMode = View.OVER_SCROLL_NEVER
        val chipRow = LinearLayout(this); chipRow.orientation = LinearLayout.HORIZONTAL; chipRow.gravity = Gravity.CENTER_VERTICAL
        chipRow.setPadding(dp(2), 0, dp(2), dp(2))
        fun addChip(c: LinearLayout) { val lp = LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(7) }; chipRow.addView(c, lp) }
        addChip(chip("device", if (s.mode == "work") "工作" else "对话", s.mode == "work") { showWorkSheet() })
        val projectName = projects.firstOrNull { it.id == s.projectId }?.name ?: "选择项目"
        addChip(chip("folder", projectName, s.projectId.isNotEmpty()) { showProjectSheet() })
        addChip(chip("shield", PERMISSION_LIST.getOrElse(s.permissionIdx) { PERMISSION_LIST[2] }.name, false) { showPermissionSheet() })
        addChip(chip("sparkle", s.skill.ifEmpty { "技能" }, s.skill.isNotEmpty()) { showSkillSheet() })
        chipScroll.addView(chipRow, ViewGroup.LayoutParams(-2, -2))
        wrap.addView(chipScroll, LinearLayout.LayoutParams(-1, -2))

        val box = LinearLayout(this); box.orientation = LinearLayout.HORIZONTAL; box.gravity = Gravity.BOTTOM or Gravity.CENTER_VERTICAL
        box.setPadding(dp(6), dp(6), dp(6), dp(6)); box.background = round(card, 28, stroke); box.elevation = dp(3).toFloat()
        val plus = circleIconBtn("plus", 38, accent, soft) { showExtraSheet() }
        box.addView(plus, LinearLayout.LayoutParams(dp(38), dp(38)).apply { rightMargin = dp(2) })

        val edit = EditText(this); edit.setText(draftText); edit.hint = "发消息或按住说话..."; edit.textSize = 15f * fontScale
        edit.typeface = fReg; edit.setTextColor(text); edit.setHintTextColor(muted); edit.background = null
        edit.inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
        edit.minLines = 1; edit.maxLines = 5; edit.setPadding(dp(6), dp(9), dp(6), dp(9))
        edit.setOnKeyListener { _, keyCode, event ->
            if (event.action == KeyEvent.ACTION_DOWN && (keyCode == KeyEvent.KEYCODE_ENTER || keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER)) {
                if (enterBehavior == "发送") { send(edit.text.toString()); true } else false
            } else false
        }
        box.addView(edit, LinearLayout.LayoutParams(0, -2, 1f))

        val sb = FrameLayout(this); sb.background = round(accent, 100); sb.isClickable = true; sb.elevation = dp(1).toFloat()
        val sIcon = GlyphView(this, if (sending) "stop" else "arrowUp", Color.WHITE, 2.3f)
        sb.addView(sIcon, FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
        sb.setOnClickListener { if (sending) stopSending() else send(edit.text.toString()) }
        box.addView(sb, LinearLayout.LayoutParams(dp(42), dp(42)).apply { leftMargin = dp(4) })
        inputEdit = edit; sendBtn = sb
        val updateSend = {
            val has = draftText.trim().isNotEmpty()
            sb.alpha = if (sending || has) 1f else 0.42f
            sb.isEnabled = sending || has
        }
        edit.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, st: Int, c: Int, a: Int) {}
            override fun onTextChanged(s: CharSequence?, st: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) { draftText = s?.toString() ?: ""; updateSend() }
        })
        updateSend()
        wrap.addView(box, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        bottomHost.addView(wrap, FrameLayout.LayoutParams(-1, -2))
    }

    private fun renderContent() {
        content.removeAllViews()
        content.setPadding(dp(14), dp(2), dp(14), if (page == "chat") dp(18) else dp(28))
        if (page == "chat") renderChat() else renderSettings()
    }

    // ---------------- chat ----------------

    private fun renderChat() {
        val s = currentSession() ?: return
        if (s.msgs.isEmpty()) renderWelcome(s) else {
            for ((idx, m) in s.msgs.withIndex()) addMessageView(s, idx, m)
        }
    }

    private fun renderWelcome(s: Session) {
        val head = LinearLayout(this); head.orientation = LinearLayout.VERTICAL; head.setPadding(dp(4), dp(10), dp(4), dp(4))
        val h = tv("有什么可以帮忙的？", 25f, true); head.addView(h)
        val model = MODEL_LIST.getOrElse(s.modelIdx) { MODEL_LIST[0] }
        val sub = tv("${if (s.mode == "work") "工作 · 本机" else "对话"}  ·  ${model.name}  ·  推理${REASON_LEVELS.getOrElse(s.reasoningIdx) { "高" }}", 12.5f, false, muted)
        sub.setPadding(0, dp(8), 0, 0); head.addView(sub)
        content.addView(head, LinearLayout.LayoutParams(-1, -2))

        if (prefs.getString("key", "").isNullOrBlank()) {
            val tip = LinearLayout(this); tip.orientation = LinearLayout.HORIZONTAL; tip.gravity = Gravity.CENTER_VERTICAL
            tip.setPadding(dp(14), dp(12), dp(12), dp(12)); tip.background = round(soft, 18, withAlpha(accent, .25f)); tip.isClickable = true
            tip.setOnClickListener { page = "settings"; renderAll(false) }
            val ic = GlyphView(this, "key", accent, 2.0f); tip.addView(ic, LinearLayout.LayoutParams(dp(20), dp(20)))
            val t = tv("尚未配置 API Key，点击前往设置填写", 13.5f, true, accent); t.setPadding(dp(10), 0, 0, 0)
            tip.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
            val ch = GlyphView(this, "chevronRight", accent, 2.0f); tip.addView(ch, LinearLayout.LayoutParams(dp(16), dp(16)))
            content.addView(tip, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
        }

        val sec = tv("试试这样问", 13f, true, muted); sec.setPadding(dp(4), dp(22), 0, dp(8)); content.addView(sec)
        val items = listOf(
            Triple("写作", "起草周报、通知、方案和邮件", "帮我写一份本周工作周报，包含本周完成、问题和下周计划"),
            Triple("编程", "代码审查、脚本与项目排错", "请帮我排查这个项目编译失败的可能原因，并给出逐步检查清单"),
            Triple("分析", "梳理资料、对比方案与总结", "把下面的资料整理成要点摘要，并列出需要进一步确认的问题："),
            Triple("规划", "把目标拆成可执行的步骤", "我想在下周内完成一个重要任务，请帮我把目标拆成每天的待办计划")
        )
        for (row in items.chunked(2)) {
            val line = LinearLayout(this); line.orientation = LinearLayout.HORIZONTAL
            for (item in row) {
                val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.setPadding(dp(14), dp(14), dp(14), dp(14))
                c.background = round(card, 22, stroke); c.isClickable = true
                c.setOnClickListener { draftText = item.third; inputEdit?.setText(draftText); inputEdit?.requestFocus() }
                val ic = GlyphView(this, when (item.first) { "写作" -> "edit"; "编程" -> "file"; "分析" -> "search"; else -> "target" }, accent, 2.0f)
                c.addView(ic, LinearLayout.LayoutParams(dp(22), dp(22)))
                val t = tv(item.first, 15.5f, true); t.setPadding(0, dp(10), 0, 0); c.addView(t)
                val d = tv(item.second, 12f, false, muted); d.setPadding(0, dp(4), 0, 0); c.addView(d)
                line.addView(c, LinearLayout.LayoutParams(0, -2, 1f).apply { if (item !== row.last()) rightMargin = dp(10) })
            }
            content.addView(line, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }

    private fun addMessageView(s: Session, idx: Int, m: Message) {
        if (m.role == "user") {
            val outer = LinearLayout(this); outer.orientation = LinearLayout.HORIZONTAL; outer.gravity = Gravity.END
            val bubble = LinearLayout(this); bubble.orientation = LinearLayout.VERTICAL
            bubble.setPadding(dp(14), dp(11), dp(14), dp(11)); bubble.background = round(if (dark) Color.parseColor("#2B2D3A") else Color.parseColor("#E9ECF4"), 22)
            val body = tv(m.content, 15f, false); body.maxWidth = dp(270); body.setTextIsSelectable(true); bubble.addView(body)
            outer.addView(bubble, LinearLayout.LayoutParams(-2, -2))
            content.addView(outer, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10); bottomMargin = dp(4) })
            return
        }
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL
        val thinking = m.content == "正在思考…" && !m.error
        if (m.error) {
            val err = LinearLayout(this); err.orientation = LinearLayout.VERTICAL; err.setPadding(dp(14), dp(12), dp(14), dp(12))
            err.background = round(withAlpha(red, if (dark) .16f else .08f), 18, withAlpha(red, .45f))
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
            val dot = View(this); dot.background = round(red, 100); row.addView(dot, LinearLayout.LayoutParams(dp(8), dp(8)))
            val t = tv("本轮运行失败", 13f, true, red); t.setPadding(dp(8), 0, 0, 0); row.addView(t)
            err.addView(row)
            val body = tv(m.content, 14f, false, text); body.setPadding(0, dp(8), 0, 0); body.setTextIsSelectable(true); err.addView(body)
            wrap.addView(err, LinearLayout.LayoutParams(-1, -2))
        } else if (thinking) {
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(0, dp(8), 0, dp(8))
            val pb = ProgressBar(this, null, android.R.attr.progressBarStyleSmall); row.addView(pb, LinearLayout.LayoutParams(dp(20), dp(20)))
            val t = tv("正在思考…", 14.5f, false, muted); t.setPadding(dp(10), 0, 0, 0); row.addView(t)
            wrap.addView(row)
        } else {
            val body = tv(m.content, 15f, false); body.setTextIsSelectable(true); body.setLineSpacing(dp(3).toFloat(), 1.16f)
            wrap.addView(body, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
        }
        if (!thinking) {
            if (m.elapsedMs > 0 && !m.error) {
                val elapsed = if (m.elapsedMs >= 60000) "已处理 ${m.elapsedMs / 60000} 分 ${(m.elapsedMs / 1000) % 60} 秒" else "已处理 ${(m.elapsedMs / 1000).coerceAtLeast(1)} 秒"
                val et = tv(elapsed, 11.5f, false, muted); et.setPadding(dp(2), dp(8), 0, dp(3)); wrap.addView(et)
            }
            val actionScroll = HorizontalScrollView(this); actionScroll.isHorizontalScrollBarEnabled = false; actionScroll.overScrollMode = View.OVER_SCROLL_NEVER
            val actions = LinearLayout(this); actions.orientation = LinearLayout.HORIZONTAL; actions.gravity = Gravity.CENTER_VERTICAL
            fun act(icon: String, label: String, tint: Int = muted, fn: () -> Unit) {
                val a = LinearLayout(this); a.orientation = LinearLayout.HORIZONTAL; a.gravity = Gravity.CENTER_VERTICAL
                a.setPadding(dp(9), dp(6), dp(9), dp(6)); a.background = round(card, 100, stroke); a.isClickable = true; a.setOnClickListener { fn() }
                val g = GlyphView(this, icon, tint, 2.0f); a.addView(g, LinearLayout.LayoutParams(dp(15), dp(15)))
                if (label.isNotEmpty()) { val t = tv(label, 11.5f, false, tint); t.setPadding(dp(5), 0, 0, 0); a.addView(t) }
                actions.addView(a, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) })
            }
            act("copy", "复制") { copyToClipboard("回答内容", m.content) }
            if (!sending) act("refresh", "重新生成") { regenerate(s, idx) }
            act("share", "分享") { shareText(m.content) }
            act("volume", "朗读") { speak(m.content) }
            act("thumbUp", "", if (m.rating == 1) accent else muted) { m.rating = if (m.rating == 1) 0 else 1; saveSessions(); renderAll(true) }
            act("thumbDown", "", if (m.rating == -1) accent else muted) { m.rating = if (m.rating == -1) 0 else -1; saveSessions(); renderAll(true) }
            if (showRelated) act("play", "相关视频") { openRelatedVideo(m.content) }
            actionScroll.addView(actions, ViewGroup.LayoutParams(-2, -2))
            wrap.addView(actionScroll, LinearLayout.LayoutParams(-1, -2))
        }
        content.addView(wrap, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10); bottomMargin = dp(4) })
    }

    private fun regenerate(s: Session, idx: Int) {
        if (sending) return
        var userIdx = idx - 1
        while (userIdx >= 0 && s.msgs[userIdx].role != "user") userIdx--
        if (userIdx < 0) return
        val prompt = s.msgs[userIdx].content
        // remove current assistant answer and everything after it
        while (s.msgs.size > idx) s.msgs.removeAt(s.msgs.lastIndex)
        s.msgs.add(Message("assistant", "正在思考…"))
        s.updatedAt = System.currentTimeMillis(); saveSessions()
        val payload = buildPayload(s)
        val sid = s.id
        sending = true; sendSessionId = sid; requestSeq++; val seq = requestSeq
        renderAll(false)
        val start = System.currentTimeMillis()
        thread {
            val result = callApi(s, payload, seq)
            val elapsed = System.currentTimeMillis() - start
            runOnUiThread {
                if (seq != requestSeq) return@runOnUiThread
                val ss = sessions.firstOrNull { it.id == sid } ?: return@runOnUiThread
                val last = ss.msgs.indexOfLast { it.content == "正在思考…" && it.role == "assistant" }
                if (last >= 0) { ss.msgs[last].content = result.first; ss.msgs[last].error = result.second; ss.msgs[last].elapsedMs = elapsed }
                ss.updatedAt = System.currentTimeMillis(); sending = false; sendSessionId = ""
                saveSessions()
                if (page == "chat" && currentId == sid) { renderAll(false); if (autoRead && !result.second) speak(result.first) }
                if (pendingPrompts.isNotEmpty()) { val nxt = pendingPrompts.removeFirst(); send(nxt) }
            }
        }
    }

    // ---------------- send / API ----------------

    private fun send(raw: String) {
        val prompt = raw.trim(); if (prompt.isEmpty()) return
        val s = currentSession() ?: return
        val key = prefs.getString("key", "")?.trim().orEmpty()
        if (key.isEmpty()) {
            Toast.makeText(this, "请先在设置页填写 API Key", Toast.LENGTH_LONG).show()
            page = "settings"; renderAll(false); return
        }
        if (sending) {
            if (followBehavior == "打断") {
                cancelCurrent(markStopped = false)
                pendingPrompts.clear()
            } else {
                pendingPrompts.addLast(prompt)
                Toast.makeText(this, if (followBehavior == "指导") "已加入引导队列" else "已加入发送队列", Toast.LENGTH_SHORT).show()
                draftText = ""; inputEdit?.setText("")
                return
            }
        }
        if (s.title == "新对话" || s.title == "新工作任务" || s.title.isBlank()) s.title = prompt.replace('\n', ' ').take(18)
        draftText = ""; inputEdit?.setText("")
        s.msgs.add(Message("user", prompt))
        s.msgs.add(Message("assistant", "正在思考…"))
        s.updatedAt = System.currentTimeMillis()
        currentId = s.id
        val payload = buildPayload(s)
        val sid = s.id
        sending = true; sendSessionId = sid; requestSeq++; val seq = requestSeq
        saveSessions(); renderAll(false)
        val start = System.currentTimeMillis()
        thread {
            val result = callApi(s, payload, seq)
            val elapsed = System.currentTimeMillis() - start
            runOnUiThread {
                if (seq != requestSeq) return@runOnUiThread
                val ss = sessions.firstOrNull { it.id == sid } ?: return@runOnUiThread
                val last = ss.msgs.indexOfLast { it.content == "正在思考…" && it.role == "assistant" }
                if (last >= 0) { ss.msgs[last].content = result.first; ss.msgs[last].error = result.second; ss.msgs[last].elapsedMs = elapsed }
                ss.updatedAt = System.currentTimeMillis(); sending = false; sendSessionId = ""
                saveSessions()
                if (page == "chat" && currentId == sid) { renderAll(false); if (autoRead && !result.second) speak(result.first) }
                if (pendingPrompts.isNotEmpty()) { val nxt = pendingPrompts.removeFirst(); send(nxt) }
            }
        }
    }

    private fun buildPayload(s: Session): JSONArray {
        val sys = StringBuilder()
        if (s.mode == "work") sys.append("你正在以工作模式协助用户完成任务，回答尽量结构化、可执行、给出明确步骤。\n")
        val custom = customInstruction.trim(); if (custom.isNotEmpty()) sys.append(custom).append("\n")
        if (memories.isNotEmpty()) sys.append("【长期记忆】\n").append(memories.joinToString("\n") { "- $it" }).append("\n")
        if (s.skill.isNotBlank()) sys.append("【当前启用技能】").append(s.skill).append("：请按照该技能的目标组织回答。\n")
        val proj = projects.firstOrNull { it.id == s.projectId }
        if (proj != null) sys.append("【当前项目】").append(proj.name).append(if (proj.desc.isNotBlank()) "（${proj.desc}）" else "").append("\n")
        sys.append("【推理强度】").append(REASON_LEVELS.getOrElse(s.reasoningIdx) { "高" }).append("，请据此控制思考深度。\n")
        if (minorMode) sys.append("【未成年人模式】请使用健康、适龄的表达，拒绝不适宜未成年人的内容。\n")
        val arr = JSONArray()
        if (sys.isNotBlank()) arr.put(JSONObject().put("role", "system").put("content", sys.toString().trim()))
        val history = s.msgs.filter { !(it.role == "assistant" && it.content == "正在思考…") }.takeLast(20)
        for (m in history) arr.put(JSONObject().put("role", if (m.role == "user") "user" else "assistant").put("content", m.content))
        return arr
    }

    private fun resolveModelId(s: Session): String {
        val custom = prefs.getString("custom_model", "")?.trim().orEmpty()
        if (custom.startsWith("ep-")) return custom
        val spec = MODEL_LIST.getOrElse(s.modelIdx) { MODEL_LIST[0] }
        if (spec.name == "自动") return if (custom.isNotEmpty()) custom else "deepseek-v4-1-flash-261214"
        if (spec.apiModel.isNotEmpty()) return spec.apiModel
        if (custom.isNotEmpty()) return custom
        return ""
    }

    private fun callApi(s: Session, messages: JSONArray, seq: Int): Pair<String, Boolean> {
        return try {
            val key = prefs.getString("key", "")?.trim().orEmpty()
            val base = prefs.getString("base", "https://ark.cn-beijing.volces.com/api/v3")?.trim()?.trimEnd('/').orEmpty()
            val model = resolveModelId(s)
            if (model.isEmpty()) return "当前模型「${MODEL_LIST.getOrElse(s.modelIdx) { MODEL_LIST[0] }.name}」尚未收录公开火山方舟 Model ID，请在设置页填写自定义接入点（ep-…）后重试。" to true
            val conn = URL("$base/chat/completions").openConnection() as HttpURLConnection
            currentConn = conn
            conn.requestMethod = "POST"; conn.connectTimeout = 25000; conn.readTimeout = 90000; conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json"); conn.setRequestProperty("Authorization", "Bearer $key")
            val body = JSONObject().put("model", model).put("messages", messages).put("stream", false)
            conn.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val txt = stream?.bufferedReader(Charsets.UTF_8)?.use { r: BufferedReader -> r.readText() } ?: ""
            if (currentConn === conn) currentConn = null
            if (seq != requestSeq) "\u5df2\u505c\u6b62\u751f\u6210" to true
            else if (code !in 200..299) {
                val friendly = when {
                    code == 401 -> "接口鉴权失败（HTTP 401），请检查 API Key 是否正确。"
                    code == 402 -> "当前请求的额度已用尽，请检查火山方舟账户余额或模型额度。"
                    code == 404 -> "接口或模型不存在（HTTP 404），请检查 API 地址与模型接入点。"
                    else -> "请求失败（HTTP $code）：${txt.take(300)}"
                }
                friendly to true
            } else try {
                val content = JSONObject(txt).getJSONArray("choices").getJSONObject(0).getJSONObject("message").getString("content")
                content.trim().ifEmpty { "（模型返回了空内容）" } to false
            } catch (_: Throwable) {
                "解析响应失败：${txt.take(300)}" to true
            }
        } catch (e: Throwable) {
            currentConn = null
            if (seq != requestSeq) "\u5df2\u505c\u6b62\u751f\u6210" to true
            else "网络错误：${e.message ?: e.javaClass.simpleName}" to true
        }
    }

    private fun stopSending() { cancelCurrent(markStopped = true); pendingPrompts.clear() }

    private fun cancelCurrent(markStopped: Boolean) {
        requestSeq++
        runCatching { currentConn?.disconnect() }; currentConn = null
        val sid = sendSessionId
        val s = sessions.firstOrNull { it.id == sid }
        if (markStopped && s != null) {
            val idx = s.msgs.indexOfLast { it.role == "assistant" && it.content == "正在思考…" }
            if (idx >= 0) { s.msgs[idx].content = "已停止生成"; s.msgs[idx].error = true }
        }
        sending = false; sendSessionId = ""
        saveSessions()
        if (page == "chat") renderAll(false)
    }

    // ---------------- drawer ----------------

    private fun renderDrawer() {
        drawerPanel.removeAllViews()
        drawerPanel.setBackgroundColor(card)
        // header
        val header = LinearLayout(this); header.orientation = LinearLayout.HORIZONTAL; header.gravity = Gravity.CENTER_VERTICAL
        header.setPadding(dp(18), dp(16), dp(10), dp(8))
        val title = tv("豆伴", 24f, true); header.addView(title, LinearLayout.LayoutParams(0, -2, 1f))
        header.addView(iconBtn("search", text, 42) { closeDrawer(); uiHandler.postDelayed({ showSearchDialog() }, 180) })
        drawerPanel.addView(header, LinearLayout.LayoutParams(-1, -2))

        val scroll = ScrollView(this); scroll.isFillViewport = false; scroll.overScrollMode = View.OVER_SCROLL_NEVER
        val dc = LinearLayout(this); dc.orientation = LinearLayout.VERTICAL; dc.setPadding(dp(10), 0, dp(10), dp(14))
        scroll.addView(dc, ViewGroup.LayoutParams(-1, -2))
        drawerPanel.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f))

        fun menuRow(icon: String, label: String, color: Int = text, trailing: String = "", iconBg: Int? = null, fn: () -> Unit) {
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
            row.setPadding(dp(10), dp(10), dp(10), dp(10)); row.isClickable = true; row.setOnClickListener { fn() }
            if (iconBg != null) {
                val av = FrameLayout(this); av.background = round(iconBg, 100)
                val g = GlyphView(this, icon, Color.WHITE, 2.0f); av.addView(g, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
                row.addView(av, LinearLayout.LayoutParams(dp(34), dp(34)))
            } else {
                val g = GlyphView(this, icon, color, 2.0f); row.addView(g, LinearLayout.LayoutParams(dp(24), dp(24)).apply { leftMargin = dp(3); rightMargin = dp(3) })
            }
            val t = tv(label, 16.5f, false); t.setPadding(dp(14), 0, 0, 0); row.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
            if (trailing.isNotEmpty()) { val tr = tv(trailing, 13f, false, muted); tr.setPadding(0, 0, dp(8), 0); row.addView(tr) }
            dc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(1) })
        }

        menuRow("user", "主对话", text, iconBg = accent) {
            val target = currentSession()?.takeIf { !it.archived } ?: sessions.firstOrNull { !it.archived }
            if (target != null) selectSession(target) else { newSession(); closeDrawer() }
        }
        menuRow("chat", "新对话") { closeDrawer(); newSession() }
        menuRow("edit", "新工作任务") { closeDrawer(); newSession(mode = "work", title = "新工作任务") }
        menuRow("clock", "定时任务") { closeDrawer(); showInfoDialog("定时任务", "第三方 Android 版本未接入后台定时调度与远程任务服务，暂不提供定时任务。可以在官方豆包客户端中创建定时任务。") }
        menuRow("grid", "插件·技能") { closeDrawer(); uiHandler.postDelayed({ showSkillSheet() }, 180) }
        menuRow(if (drawerExpanded) "chevronUp" else "more", if (drawerExpanded) "收起" else "更多") { drawerExpanded = !drawerExpanded; renderDrawer() }
        if (drawerExpanded) {
            menuRow("folder", "项目") { closeDrawer(); uiHandler.postDelayed({ showProjectSheet() }, 180) }
            menuRow("sparkle", "AI创作") { closeDrawer(); showInfoDialog("AI 创作", "图片、视频与音乐生成需要官方豆包服务。第三方客户端仅提供模型对话与本地提示词技能。") }
            menuRow("book", "资料库") { closeDrawer(); uiHandler.postDelayed({ showStorageDialog() }, 180) }
        }

        val recentHead = LinearLayout(this); recentHead.orientation = LinearLayout.HORIZONTAL; recentHead.gravity = Gravity.CENTER_VERTICAL
        recentHead.setPadding(dp(8), dp(18), dp(8), dp(6))
        val rt = tv("最近", 12.5f, true, muted); recentHead.addView(rt, LinearLayout.LayoutParams(0, -2, 1f))
        recentHead.addView(iconBtn("more", muted, 34) { closeDrawer(); uiHandler.postDelayed({ showArchivedDialog() }, 180) })
        dc.addView(recentHead, LinearLayout.LayoutParams(-1, -2))

        val list = sessions.filter { !it.archived }.sortedByDescending { it.updatedAt }
        if (list.isEmpty()) {
            val empty = tv("暂无会话", 13.5f, false, muted); empty.setPadding(dp(12), dp(14), 0, 0); dc.addView(empty)
        }
        for (s in list) {
            val selected = s.id == currentId
            val row = LinearLayout(this); row.orientation = LinearLayout.VERTICAL; row.setPadding(dp(12), dp(10), dp(6), dp(10))
            row.background = round(if (selected) soft else Color.TRANSPARENT, 18); row.isClickable = true; row.setOnClickListener { selectSession(s) }
            val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL
            val st = tv(s.title, 15.5f, selected, if (selected) accent else text); st.maxLines = 1; st.ellipsize = android.text.TextUtils.TruncateAt.END
            top.addView(st, LinearLayout.LayoutParams(0, -2, 1f))
            val mb = FrameLayout(this); mb.background = rippleBg(); mb.isClickable = true; mb.setOnClickListener { showSessionMenu(s) }
            val mg = GlyphView(this, "more", muted, 2.0f); mb.addView(mg, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
            top.addView(mb, LinearLayout.LayoutParams(dp(32), dp(30)))
            row.addView(top, LinearLayout.LayoutParams(-1, -2))
            val time = SimpleDateFormat("MM-dd HH:mm", Locale.CHINA).format(java.util.Date(s.updatedAt))
            val sub = tv("${s.msgs.size} 条消息 · $time", 11.5f, false, muted); sub.setPadding(0, dp(5), 0, 0); row.addView(sub)
            dc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(3) })
        }

        // bottom account
        val div = dividerView(dp(10)); drawerPanel.addView(div)
        val bottom = LinearLayout(this); bottom.orientation = LinearLayout.HORIZONTAL; bottom.gravity = Gravity.CENTER_VERTICAL
        bottom.setPadding(dp(16), dp(10), dp(8), dp(14))
        val av = avatarView(42); bottom.addView(av)
        val nameCol = LinearLayout(this); nameCol.orientation = LinearLayout.VERTICAL; nameCol.setPadding(dp(12), 0, 0, 0)
        val name = tv(nickname, 15.5f, true); name.maxLines = 1; name.ellipsize = android.text.TextUtils.TruncateAt.END
        val sub = tv("本地账号 · 点击管理", 11f, false, muted); sub.setPadding(0, dp(4), 0, 0)
        nameCol.addView(name); nameCol.addView(sub); nameCol.setOnClickListener { closeDrawer(); uiHandler.postDelayed({ showProfileDialog() }, 180) }
        bottom.addView(nameCol, LinearLayout.LayoutParams(0, -2, 1f))
        bottom.addView(iconBtn("bell", text, 40) { closeDrawer(); showInfoDialog("通知设置", "第三方版本目前不发送系统通知，也不会在后台常驻。消息与设置均保存在本机。") })
        bottom.addView(iconBtn("settings", text, 40) { closeDrawer(); page = "settings"; renderAll(false) })
        drawerPanel.addView(bottom, LinearLayout.LayoutParams(-1, -2))
    }

    // ---------------- settings ----------------

    private fun renderSettings() {
        // profile card
        val profile = LinearLayout(this); profile.orientation = LinearLayout.HORIZONTAL; profile.gravity = Gravity.CENTER_VERTICAL
        profile.setPadding(dp(16), dp(14), dp(14), dp(14)); profile.background = round(card, 22, stroke); profile.isClickable = true
        profile.setOnClickListener { showProfileDialog() }
        profile.addView(avatarView(48))
        val pc = LinearLayout(this); pc.orientation = LinearLayout.VERTICAL; pc.setPadding(dp(12), 0, 0, 0)
        pc.addView(tv(nickname, 17f, true))
        val sub = tv("本地账号 · 第三方客户端（非官方）", 11.5f, false, muted); sub.setPadding(0, dp(4), 0, 0); pc.addView(sub)
        profile.addView(pc, LinearLayout.LayoutParams(0, -2, 1f))
        val mg = tv("管理", 13.5f, false, muted); profile.addView(mg)
        val ch = GlyphView(this, "chevronRight", muted, 2.0f); profile.addView(ch, LinearLayout.LayoutParams(dp(16), dp(16)).apply { leftMargin = dp(2) })
        content.addView(profile, LinearLayout.LayoutParams(-1, -2))

        val blue = Color.parseColor("#2F6BFF"); val purple = Color.parseColor("#7C4DFF"); val gray = Color.parseColor("#7B7E8A")
        val greenC = Color.parseColor("#27BE58"); val redC = Color.parseColor("#FF4D4F"); val orange = Color.parseColor("#FF8A34")

        fun group(block: (LinearLayout) -> Unit): LinearLayout {
            val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.background = round(card, 22, stroke)
            c.setPadding(0, dp(4), 0, dp(4)); block(c); content.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }); return c
        }
        fun addRow(c: LinearLayout, glyph: String, color: Int, title: String, value: String = "", toggle: Boolean? = null, onClick: (() -> Unit)? = null) {
            if (c.childCount > 0) c.addView(dividerView(dp(58)))
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
            row.minimumHeight = dp(56); row.setPadding(dp(14), dp(8), dp(14), dp(8))
            row.addView(settingsIcon(glyph, color, 34))
            val t = tv(title, 15f, false); t.setPadding(dp(12), 0, dp(8), 0); row.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
            if (toggle != null) {
                val sw = makeSwitch(toggle) { _ -> onClick?.invoke() }
                row.addView(sw)
                row.setOnClickListener { sw.toggle() }
            } else {
                if (value.isNotEmpty()) { val v = tv(value, 13f, false, muted); v.maxLines = 1; v.ellipsize = android.text.TextUtils.TruncateAt.END; row.addView(v) }
                if (onClick != null) {
                    val ch = GlyphView(this, "chevronRight", withAlpha(muted, .75f), 2.0f); row.addView(ch, LinearLayout.LayoutParams(dp(16), dp(16)).apply { leftMargin = dp(2) })
                    row.isClickable = true; row.setOnClickListener { onClick.invoke() }
                }
            }
            c.addView(row, LinearLayout.LayoutParams(-1, -2))
        }

        val apiKey = prefs.getString("key", "")?.trim().orEmpty()
        val baseUrl = prefs.getString("base", "https://ark.cn-beijing.volces.com/api/v3")?.trim().orEmpty()
        val customModel = prefs.getString("custom_model", "")?.trim().orEmpty()
        group { c ->
            addRow(c, "key", blue, "API Key", if (apiKey.isEmpty()) "未配置" else "已配置 · 尾号${apiKey.takeLast(4)}") { showApiKeyDialog() }
            addRow(c, "globe", purple, "接口地址", baseUrl.removePrefix("https://").removePrefix("http://").let { if (it.length > 26) it.take(26) + "…" else it }) { showBaseDialog() }
            addRow(c, "sparkle", greenC, "自定义模型 / 接入点", customModel.ifEmpty { "自动匹配" }) { showCustomModelDialog() }
        }
        group { c ->
            addRow(c, "sparkle", gray, "订阅豆包", "享更多额度") { showSubscriptionInfo() }
            addRow(c, "play", blue, "订阅与额度管理") { showSubscriptionInfo() }
        }
        group { c ->
            addRow(c, "palette", blue, "豆包形象") { showProfileDialog() }
            addRow(c, "volume", purple, "声音") { showSoundDialog() }
            addRow(c, "font", gray, "字号与背景") { showAppearanceDialog() }
            addRow(c, "book", blue, "记忆", if (memories.isEmpty()) "未开启" else "已开启") { showMemoryDialog() }
            addRow(c, "bell", purple, "通知设置") { showInfoDialog("通知设置", "第三方版本目前不发送系统通知，也不会在后台常驻。消息与设置均保存在本机。") }
        }
        group { c ->
            addRow(c, "chat", blue, "开启新话题") { newSession() }
            addRow(c, "search", blue, "查找聊天内容") { showSearchDialog() }
            addRow(c, "edit", blue, "启动豆包时打开新对话", toggle = launchNewChat) { launchNewChat = !launchNewChat; prefs.edit().putBoolean("launch_new_chat", launchNewChat).apply() }
            addRow(c, "device", blue, "默认开启模式", if (defaultMode == "work") "工作" else "对话") { showDefaultModeDialog() }
            addRow(c, "sparkle", purple, "新对话默认模型", MODEL_LIST[defaultModelIdx].name) { showModelSheet(forDefault = true) }
            addRow(c, "grid", blue, "工作模式设置") { showWorkSettingsDialog() }
            addRow(c, "layers", greenC, "多条消息跟进行为", followBehavior) { showFollowBehaviorDialog() }
            addRow(c, "file", greenC, "键盘回车键行为", enterBehavior) { showEnterBehaviorDialog() }
            addRow(c, "sparkle", blue, "内容生成与产物设置") { showContentSettings() }
            addRow(c, "shield", greenC, "未成年人模式", toggle = minorMode) { minorMode = !minorMode; prefs.edit().putBoolean("minor_mode", minorMode).apply() }
            addRow(c, "play", blue, "回答展示相关视频", toggle = showRelated) { showRelated = !showRelated; prefs.edit().putBoolean("show_related", showRelated).apply() }
        }
        group { c ->
            addRow(c, "book", blue, "资料库存储") { showStorageDialog() }
            addRow(c, "wallet", blue, "钱包") { showOfficialOnlyDialog("钱包") }
            addRow(c, "bag", blue, "我的订单") { showOfficialOnlyDialog("我的订单") }
            addRow(c, "archive", greenC, "已归档内容") { showArchivedDialog() }
        }
        group { c ->
            addRow(c, "trash", greenC, "清理缓存", cacheSizeText()) { clearCacheWithConfirm() }
            addRow(c, "lock", blue, "隐私与权限") { showPrivacyDialog() }
            addRow(c, "device", blue, "豆包可用设备") { showDeviceDialog() }
            addRow(c, "help", purple, "帮助与反馈") { showHelpDialog() }
            addRow(c, "globe", purple, "豆包官网") { openUrl("https://www.doubao.com/chat/") }
            addRow(c, "info", blue, "关于豆包") { showAboutDialog() }
            addRow(c, "phone", greenC, "我的智能设备") { showSmartDeviceDialog() }
        }
        group { c ->
            addRow(c, "user", gray, "切换账号") { showProfileDialog() }
            addRow(c, "logout", redC, "退出登录") { showLogoutDialog() }
        }

        val foot = LinearLayout(this); foot.orientation = LinearLayout.VERTICAL; foot.gravity = Gravity.CENTER_HORIZONTAL; foot.setPadding(0, dp(24), 0, dp(10))
        val f1 = tv("Version: $VERSION", 12f, false, muted); f1.gravity = Gravity.CENTER; foot.addView(f1)
        val f2 = tv("豆伴 · 第三方 Android 原生客户端（非官方）", 12.5f, true, accent); f2.gravity = Gravity.CENTER; f2.setPadding(0, dp(8), 0, 0); foot.addView(f2)
        val f3 = tv("模型服务由火山方舟 / OpenAI 兼容接口提供", 11.5f, false, muted); f3.gravity = Gravity.CENTER; f3.setPadding(0, dp(5), 0, 0); foot.addView(f3)
        content.addView(foot)
    }

    // ---------------- sheets & dialogs ----------------

    private fun showSheet(heightFrac: Float, title: String, build: (LinearLayout) -> Unit) {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        activeSheet = dlg
        dlg.setOnDismissListener { if (activeSheet === dlg) activeSheet = null }
        val rootSheet = LinearLayout(this); rootSheet.orientation = LinearLayout.VERTICAL; rootSheet.background = roundTop(card, 26)
        val handle = View(this); handle.background = round(withAlpha(muted, .45f), 100)
        rootSheet.addView(handle, LinearLayout.LayoutParams(dp(38), dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(9) })
        val header = LinearLayout(this); header.orientation = LinearLayout.HORIZONTAL; header.gravity = Gravity.CENTER_VERTICAL
        header.setPadding(dp(20), dp(8), dp(10), dp(4))
        val ht = tv(title, 18f, true); header.addView(ht, LinearLayout.LayoutParams(0, -2, 1f))
        val closeBtn = iconBtn("close", muted, 40) { dlg.dismiss() }; closeBtn.layoutParams = LinearLayout.LayoutParams(dp(40), dp(40)); header.addView(closeBtn)
        rootSheet.addView(header, LinearLayout.LayoutParams(-1, -2))
        val sv = ScrollView(this); sv.overScrollMode = View.OVER_SCROLL_NEVER
        val body = LinearLayout(this); body.orientation = LinearLayout.VERTICAL; body.setPadding(dp(18), dp(4), dp(18), dp(22))
        sv.addView(body, ViewGroup.LayoutParams(-1, -2)); rootSheet.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        build(body)
        dlg.setContentView(rootSheet, ViewGroup.LayoutParams(-1, -1))
        dlg.setOnShowListener {
            val dm = resources.displayMetrics
            dlg.window?.setLayout(dm.widthPixels, (dm.heightPixels * heightFrac).toInt())
            dlg.window?.setGravity(Gravity.BOTTOM)
            dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            dlg.window?.attributes = dlg.window?.attributes?.apply { dimAmount = 0.38f } ?: return@setOnShowListener
        }
        dlg.show()
    }

    private fun showMessageDialog(title: String, message: String, positive: String = "知道了", negative: String? = null, onPositive: (() -> Unit)? = null) {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(16)); box.background = round(card, 24, stroke)
        box.addView(tv(title, 18f, true))
        val msg = tv(message, 14f, false, text); msg.setLineSpacing(dp(3).toFloat(), 1.15f); msg.setPadding(0, dp(12), 0, dp(12)); box.addView(msg)
        val btnRow = LinearLayout(this); btnRow.orientation = LinearLayout.HORIZONTAL; btnRow.gravity = Gravity.END
        if (negative != null) {
            val nb = TextView(this); nb.text = negative; nb.textSize = 15f * fontScale; nb.setTextColor(muted); nb.typeface = fBold; nb.setPadding(dp(14), dp(10), dp(14), dp(10)); nb.isClickable = true
            nb.setOnClickListener { dlg.dismiss() }; btnRow.addView(nb)
        }
        val pb = TextView(this); pb.text = positive; pb.textSize = 15f * fontScale; pb.setTextColor(accent); pb.typeface = fBold; pb.setPadding(dp(16), dp(10), dp(14), dp(10)); pb.isClickable = true
        pb.setOnClickListener { dlg.dismiss(); onPositive?.invoke() }; btnRow.addView(pb)
        box.addView(btnRow, LinearLayout.LayoutParams(-1, -2))
        dlg.setContentView(box); dlg.show()
        val dm = resources.displayMetrics; dlg.window?.setLayout((dm.widthPixels * 0.88f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT)
        dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showConfirmDialog(title: String, message: String, confirmLabel: String, onConfirm: () -> Unit) {
        showMessageDialog(title, message, positive = confirmLabel, negative = "取消", onPositive = onConfirm)
    }

    private fun showInfoDialog(title: String, message: String) { showMessageDialog(title, message) }

    private fun showInputDialog(title: String, hint: String, initial: String = "", multiline: Boolean = false, password: Boolean = false, onSave: (String) -> Unit) {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(14)); box.background = round(card, 24, stroke)
        box.addView(tv(title, 18f, true))
        val input = EditText(this); input.setText(initial); input.hint = hint; input.textSize = 14.5f * fontScale; input.typeface = fReg; input.setTextColor(text); input.setHintTextColor(muted)
        input.background = round(card, 14, stroke); input.setPadding(dp(12), dp(10), dp(12), dp(10))
        if (password) { input.inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD } else if (multiline) { input.minLines = 4; input.gravity = Gravity.TOP or Gravity.START } else input.maxLines = 1
        box.addView(input, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.END
        val cancel = TextView(this); cancel.text = "取消"; cancel.textSize = 15f * fontScale; cancel.setTextColor(muted); cancel.typeface = fBold; cancel.setPadding(dp(14), dp(12), dp(14), dp(10)); cancel.isClickable = true; cancel.setOnClickListener { dlg.dismiss() }
        val ok = TextView(this); ok.text = "保存"; ok.textSize = 15f * fontScale; ok.setTextColor(accent); ok.typeface = fBold; ok.setPadding(dp(16), dp(12), dp(12), dp(10)); ok.isClickable = true
        ok.setOnClickListener { val v = input.text.toString().trim(); dlg.dismiss(); onSave(v) }
        row.addView(cancel); row.addView(ok); box.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.9f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun addSheetRow(parent: LinearLayout, title: String, desc: String = "", selected: Boolean = false, trailing: String = "", onClick: () -> Unit) {
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        row.setPadding(dp(12), dp(12), dp(12), dp(12)); row.background = round(if (selected) soft else Color.TRANSPARENT, 16)
        row.isClickable = true; row.setOnClickListener { onClick() }
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL
        val t = tv(title, 15f, selected, if (selected) accent else text); col.addView(t)
        if (desc.isNotEmpty()) { val d = tv(desc, 12f, false, muted); d.setPadding(0, dp(4), 0, 0); col.addView(d) }
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (trailing.isNotEmpty()) { val tr = tv(trailing, 12.5f, false, muted); tr.setPadding(dp(8), 0, dp(8), 0); row.addView(tr) }
        if (selected) { val ck = GlyphView(this, "check", accent, 2.3f); row.addView(ck, LinearLayout.LayoutParams(dp(18), dp(18))) }
        parent.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
    }

    private fun sheetSection(parent: LinearLayout, title: String) {
        val t = tv(title, 12.5f, true, muted); t.setPadding(dp(12), dp(16), 0, dp(6)); parent.addView(t)
    }

    private fun sheetNote(parent: LinearLayout, note: String) {
        val t = tv(note, 12f, false, muted); t.setLineSpacing(dp(2).toFloat(), 1.12f); t.setPadding(dp(12), dp(12), dp(12), 0); parent.addView(t)
    }

    private fun showWorkSheet() {
        val s = currentSession() ?: return
        showSheet(0.72f, "工作模式") { body ->
            sheetSection(body, "运行位置")
            addSheetRow(body, "对话", "日常问答、资料整理与轻量写作", s.mode == "chat") { s.mode = "chat"; s.updatedAt = System.currentTimeMillis(); saveSessions(); refreshAfterSheet(); closeSheetOn(body) }
            addSheetRow(body, "工作 · 本机", "偏向任务执行与步骤化回答，保留本机对话能力", s.mode == "work") { s.mode = "work"; s.updatedAt = System.currentTimeMillis(); saveSessions(); refreshAfterSheet(); closeSheetOn(body) }
            sheetNote(body, "云电脑与远程桌面属于官方客户端能力，第三方版本仅在本机运行，不会控制其他电脑。")
            body.addView(dividerView(dp(8)))
            sheetSection(body, "工作配置")
            addSheetRow(body, "模型", MODEL_LIST.getOrElse(s.modelIdx) { MODEL_LIST[0] }.name, trailing = "切换") { openAfterClose(body) { showModelSheet(false) } }
            addSheetRow(body, "推理强度", REASON_LEVELS.getOrElse(s.reasoningIdx) { "高" }, trailing = "切换") { openAfterClose(body) { showReasoningSheet() } }
            addSheetRow(body, "权限", PERMISSION_LIST.getOrElse(s.permissionIdx) { PERMISSION_LIST[2] }.name, trailing = "切换") { openAfterClose(body) { showPermissionSheet() } }
            addSheetRow(body, "项目", projects.firstOrNull { it.id == s.projectId }?.name ?: "未选择", trailing = "选择") { openAfterClose(body) { showProjectSheet() } }
            addSheetRow(body, "技能", s.skill.ifEmpty { "未选择" }, trailing = "选择") { openAfterClose(body) { showSkillSheet() } }
            addSheetRow(body, "订阅与额度", "官方 App 专属") { openAfterClose(body) { showSubscriptionInfo() } }
        }
    }

    private fun refreshAfterSheet() { uiHandler.postDelayed({ renderAll(true) }, 80) }
    private fun closeSheetOn(view: View) { activeSheet?.dismiss() }
    private fun openAfterClose(view: View, fn: () -> Unit) {
        activeSheet?.dismiss()
        uiHandler.postDelayed(fn, 180)
    }

    private fun showModelSheet(forDefault: Boolean) {
        val blue = accent
        val orange = Color.parseColor("#FF8A34")
        val s = currentSession()
        val curIdx = if (forDefault) defaultModelIdx else (s?.modelIdx ?: 0)
        showSheet(0.86f, if (forDefault) "新对话默认模型" else "选择模型") { body ->
            sheetNote(body, "「自动」在本机默认使用 DeepSeek V4.1 Flash；火山方舟公开 Model ID 已自动绑定，未收录模型需在设置页填写自定义接入点（ep-…）。")
            for ((i, m) in MODEL_LIST.withIndex()) {
                val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
                row.setPadding(dp(12), dp(10), dp(12), dp(10)); row.background = round(if (i == curIdx) soft else Color.TRANSPARENT, 16); row.isClickable = true
                row.setOnClickListener {
                    if (forDefault) { defaultModelIdx = i; savePreferences() } else if (s != null) { s.modelIdx = i; s.updatedAt = System.currentTimeMillis(); saveSessions() }
                    closeSheetOn(row); refreshAfterSheet()
                }
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL
                val line1 = LinearLayout(this); line1.orientation = LinearLayout.HORIZONTAL; line1.gravity = Gravity.CENTER_VERTICAL
                val name = tv(m.name, 15f, i == curIdx, if (i == curIdx) accent else text); line1.addView(name)
                if (m.badge.isNotEmpty()) {
                    val badge = TextView(this); badge.text = m.badge; badge.textSize = 10.5f * fontScale; badge.setTextColor(if (m.badge.contains("优惠")) green else if (m.badge.contains("下线")) orange else blue); badge.setTypeface(fBold)
                    badge.setPadding(dp(7), dp(2), dp(7), dp(2)); badge.background = round(withAlpha(if (m.badge.contains("优惠")) green else if (m.badge.contains("下线")) orange else blue, .12f), 100)
                    line1.addView(badge, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(7) })
                }
                col.addView(line1)
                val suffix = when { m.name == "自动" -> ""; m.apiModel.isEmpty() -> " · 需自定义接入点"; else -> " · 已收录" }
                val desc = tv(m.desc + suffix, 11.5f, false, muted); desc.setPadding(0, dp(4), 0, 0); col.addView(desc)
                row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
                val rate = tv(m.rate, 12.5f, false, muted); rate.setPadding(dp(8), 0, dp(6), 0); row.addView(rate)
                if (i == curIdx) { val ck = GlyphView(this, "check", accent, 2.3f); row.addView(ck, LinearLayout.LayoutParams(dp(18), dp(18))) }
                body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
            }
        }
    }

    private fun showReasoningSheet() {
        val s = currentSession() ?: return
        showSheet(0.55f, "推理强度") { body ->
            sheetNote(body, "控制模型回答时的思考深度；更高强度适合复杂分析与多步骤任务。")
            for ((i, lvl) in REASON_LEVELS.withIndex()) addSheetRow(body, lvl, when (i) { 0 -> "快速响应，适合简单问题"; 1 -> "均衡速度与质量"; 2 -> "推荐，适合日常工作"; 3 -> "更深入分析，适合复杂任务"; else -> "最深推理，耗时更长" }, s.reasoningIdx == i) {
                s.reasoningIdx = i; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body); refreshAfterSheet()
            }
        }
    }

    private fun showPermissionSheet() {
        val s = currentSession() ?: return
        showSheet(0.62f, "权限") { body ->
            for ((i, p) in PERMISSION_LIST.withIndex()) addSheetRow(body, p.name, p.desc, s.permissionIdx == i) {
                s.permissionIdx = i; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body); refreshAfterSheet()
            }
            sheetNote(body, "第三方 Android 版当前不执行本地文件或浏览器操作，权限预设仅保存于当前会话配置。")
        }
    }

    private fun showSkillSheet() {
        val s = currentSession() ?: return
        showSheet(0.88f, "技能与插件") { body ->
            if (s.skill.isNotEmpty()) addSheetRow(body, "清除当前技能", s.skill, trailing = "清除") {
                s.skill = ""; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body); refreshAfterSheet()
            }
            sheetSection(body, "技能 · 提示词模板（点击启用）")
            for (sk in SKILL_LIST) addSheetRow(body, sk.name, sk.desc, s.skill == sk.name) {
                s.skill = if (s.skill == sk.name) "" else sk.name; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body); refreshAfterSheet()
            }
            sheetNote(body, "技能名称与官方客户端保持一致；第三方版将技能作为提示词附加到系统指令，涉及系统操作、云端文件的技能需要官方客户端。")
            sheetSection(body, "插件 · 官方能力清单")
            for (pl in PLUGIN_LIST) {
                val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(12), dp(9), dp(12), dp(9))
                val box = FrameLayout(this); box.background = round(pl.color, 12); val g = GlyphView(this, "plug", Color.WHITE, 2.0f); box.addView(g, FrameLayout.LayoutParams(dp(17), dp(17), Gravity.CENTER))
                row.addView(box, LinearLayout.LayoutParams(dp(30), dp(30)))
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(10), 0, 0, 0)
                col.addView(tv(pl.name, 14f, true)); val d = tv(pl.desc, 11.5f, false, muted); d.setPadding(0, dp(3), 0, 0); col.addView(d)
                row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
                row.isClickable = true; row.setOnClickListener { showInfoDialog("插件 · ${pl.name}", "「${pl.name}」属于官方客户端的插件能力，第三方版本仅展示清单，不会冒充官方插件调用。") }
                body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
            }
        }
    }

    private fun showProjectSheet() {
        val s = currentSession() ?: return
        showSheet(0.66f, "选择项目") { body ->
            addSheetRow(body, "选择项目", "不指定项目，直接对话", s.projectId.isEmpty()) {
                s.projectId = ""; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body); refreshAfterSheet()
            }
            for (p in projects) {
                val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
                row.setPadding(dp(12), dp(10), dp(12), dp(10)); row.background = round(if (s.projectId == p.id) soft else Color.TRANSPARENT, 16); row.isClickable = true
                row.setOnClickListener { s.projectId = p.id; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(row); refreshAfterSheet() }
                row.setOnLongClickListener { confirmDeleteProject(p); true }
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(tv(p.name, 15f, s.projectId == p.id, if (s.projectId == p.id) accent else text))
                if (p.desc.isNotBlank()) { val d = tv(p.desc, 12f, false, muted); d.setPadding(0, dp(4), 0, 0); col.addView(d) }
                row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
                if (s.projectId == p.id) { val ck = GlyphView(this, "check", accent, 2.3f); row.addView(ck, LinearLayout.LayoutParams(dp(18), dp(18))) }
                body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
            }
            val add = TextView(this); add.text = "＋ 创建新项目"; add.textSize = 15f * fontScale; add.typeface = fBold; add.setTextColor(accent); add.setPadding(dp(16), dp(14), dp(16), dp(14)); add.background = round(card, 16, withAlpha(accent, .4f)); add.isClickable = true
            add.setOnClickListener { openAfterClose(add) { showInputDialog("创建新项目", "项目名称", "新项目") { name -> if (name.isNotBlank()) { val p = Project("p_" + UUID.randomUUID().toString().take(6), name, ""); projects.add(p); saveProjects(); s.projectId = p.id; saveSessions(); refreshAfterSheet() } } } }
            body.addView(add, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
            sheetNote(body, "长按项目可删除。项目名称与描述会随对话一起作为上下文提示。")
        }
    }

    private fun confirmDeleteProject(p: Project) {
        showConfirmDialog("删除项目", "确定删除项目「${p.name}」吗？关联会话不会被删除。", "删除") {
            projects.removeAll { it.id == p.id }
            for (ss in sessions) if (ss.projectId == p.id) ss.projectId = ""
            saveProjects(); saveSessions(); refreshAfterSheet()
        }
    }

    private fun showExtraSheet() {
        showSheet(0.62f, "更多操作") { body ->
            addSheetRow(body, "新对话", "按默认模式创建一个新会话") { closeSheetOn(body); newSession() }
            addSheetRow(body, "清空当前对话", "删除当前会话中的全部消息") {
                val s = currentSession(); closeSheetOn(body)
                if (s != null && s.msgs.isNotEmpty()) showConfirmDialog("清空当前对话", "确定清空当前会话的全部消息吗？", "清空") { s.msgs.clear(); s.title = "新对话"; s.updatedAt = System.currentTimeMillis(); saveSessions(); renderAll(false) }
            }
            addSheetRow(body, "记忆", if (memories.isEmpty()) "未开启" else "已开启 · ${memories.size} 条") { openAfterClose(body) { showMemoryDialog() } }
            addSheetRow(body, "项目", "${projects.size} 个项目") { openAfterClose(body) { showProjectSheet() } }
            addSheetRow(body, "技能与插件", "提示词技能与官方插件清单") { openAfterClose(body) { showSkillSheet() } }
            addSheetRow(body, "查找聊天内容") { openAfterClose(body) { showSearchDialog() } }
            addSheetRow(body, "设置") { closeSheetOn(body); page = "settings"; renderAll(false) }
        }
    }

    private fun showCurrentSessionMenu() {
        val s = currentSession()
        if (s == null) { page = "settings"; renderAll(false); return }
        showSessionMenu(s)
    }

    private fun showSessionMenu(s: Session) {
        showSheet(0.58f, "会话操作") { body ->
            val head = tv(s.title, 16f, true); head.setPadding(dp(12), dp(4), dp(12), dp(8)); body.addView(head)
            addSheetRow(body, "重命名", "修改当前会话标题") { openAfterClose(body) { showInputDialog("重命名会话", "会话标题", s.title) { v -> if (v.isNotBlank()) { s.title = v; s.updatedAt = System.currentTimeMillis(); saveSessions(); refreshAfterSheet() } } } }
            addSheetRow(body, "复制全部文本", "复制所有消息到剪贴板") {
                val txt = s.msgs.joinToString("\n\n") { (if (it.role == "user") "用户：" else "助手：") + it.content }
                copyToClipboard("会话文本", txt); closeSheetOn(body)
            }
            addSheetRow(body, if (s.archived) "取消归档" else "归档会话", if (s.archived) "恢复到最近会话" else "移动到已归档内容") {
                s.archived = !s.archived; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(body)
                if (s.archived && s.id == currentId) { currentId = sessions.filter { !it.archived }.maxByOrNull { it.updatedAt }?.id ?: ""; if (currentId.isEmpty()) newSession(renderNow = false) }
                refreshAfterSheet()
            }
            addSheetRow(body, "删除会话", "删除后无法恢复", trailing = "删除") {
                closeSheetOn(body)
                showConfirmDialog("删除会话", "确定删除会话「${s.title}」吗？", "删除") {
                    sessions.removeAll { it.id == s.id }
                    if (currentId == s.id) { currentId = sessions.filter { !it.archived }.maxByOrNull { it.updatedAt }?.id ?: ""; if (currentId.isEmpty()) newSession(renderNow = false) }
                    saveSessions(); renderAll(false)
                }
            }
        }
    }

    private fun showSettingsMoreSheet() {
        showSheet(0.42f, "设置选项") { body ->
            addSheetRow(body, "回到对话") { closeSheetOn(body); page = "chat"; renderAll(false) }
            addSheetRow(body, "清理缓存", cacheSizeText()) { closeSheetOn(body); clearCacheWithConfirm() }
            addSheetRow(body, "关于豆包") { openAfterClose(body) { showAboutDialog() } }
        }
    }

    // ---------------- settings dialogs ----------------

    private fun showSubscriptionInfo() { showInfoDialog("订阅与额度", "当前为第三方 Android 原生客户端，未接入豆包官方账号、订阅、钱包与订单系统。\n\n如需使用模型对话，请在设置页配置火山方舟或 OpenAI 兼容 API Key；官方订阅与额度请前往官方豆包 App 管理。") }

    private fun showOfficialOnlyDialog(name: String) {
        showInfoDialog(name, "「$name」属于官方豆包账号体系能力，第三方客户端不提供，也不会伪造官方数据。请前往官方豆包 App 查看。")
    }

    private fun showProfileDialog() {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(14)); box.background = round(card, 24, stroke)
        box.addView(tv("账号与形象", 18f, true))
        val note = tv("第三方版本使用本机本地身份，不需要也不会索取官方豆包账号密码。", 12f, false, muted); note.setPadding(0, dp(6), 0, dp(10)); box.addView(note)
        val input = EditText(this); input.setText(nickname); input.hint = "本地昵称"; input.textSize = 14.5f * fontScale; input.typeface = fReg; input.setTextColor(text); input.setHintTextColor(muted)
        input.background = round(card, 14, stroke); input.setPadding(dp(12), dp(10), dp(12), dp(10)); box.addView(input)
        val colors = listOf(Color.parseColor("#3B6EF6"), Color.parseColor("#7C4DFF"), Color.parseColor("#27BE58"), Color.parseColor("#FF8A34"), Color.parseColor("#E5484D"), Color.parseColor("#7B7E8A"))
        val cr = LinearLayout(this); cr.orientation = LinearLayout.HORIZONTAL; cr.gravity = Gravity.CENTER_VERTICAL; cr.setPadding(0, dp(14), 0, dp(4))
        for (c in colors) {
            val sw = View(this); sw.background = round(c, 100, if (c == avatarColor) accent else stroke, if (c == avatarColor) 3 else 1); sw.isClickable = true
            sw.setOnClickListener { avatarColor = c; showProfileDialog() }
            cr.addView(sw, LinearLayout.LayoutParams(dp(34), dp(34)).apply { rightMargin = dp(10) })
        }
        box.addView(cr)
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.END
        val cancel = TextView(this); cancel.text = "取消"; cancel.textSize = 15f * fontScale; cancel.setTextColor(muted); cancel.typeface = fBold; cancel.setPadding(dp(14), dp(12), dp(14), dp(10)); cancel.setOnClickListener { dlg.dismiss() }
        val ok = TextView(this); ok.text = "保存"; ok.textSize = 15f * fontScale; ok.setTextColor(accent); ok.typeface = fBold; ok.setPadding(dp(16), dp(12), dp(12), dp(10)); ok.setOnClickListener {
            val v = input.text.toString().trim(); if (v.isNotEmpty()) nickname = v; savePreferences(); dlg.dismiss(); renderAll(true)
        }
        row.addView(cancel); row.addView(ok); box.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.9f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showAppearanceDialog() {
        showSheet(0.76f, "字号与背景") { body ->
            sheetSection(body, "主题")
            val curTheme = prefs.getString("theme", "system")
            for ((k, l) in listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统")) addSheetRow(body, l, selected = curTheme == k) {
                prefs.edit().putString("theme", k).apply(); closeSheetOn(body); loadPreferences(); uiHandler.postDelayed({ renderAll(false) }, 100)
            }
            sheetSection(body, "字号")
            val sizes = listOf(0.9f to "小", 1.0f to "标准", 1.15f to "大", 1.3f to "特大")
            for ((v, l) in sizes) addSheetRow(body, l, selected = kotlin.math.abs(fontScale - v) < 0.02f) {
                fontScale = v; prefs.edit().putFloat("font_scale", v).apply(); closeSheetOn(body); refreshAfterSheet()
            }
            sheetSection(body, "背景")
            for ((k, l) in listOf("default" to "默认", "warm" to "暖白", "mint" to "护眼绿", "lavender" to "淡紫")) addSheetRow(body, l, selected = bgStyle == k) {
                bgStyle = k; prefs.edit().putString("bg_style", k).apply(); closeSheetOn(body); refreshAfterSheet()
            }
            sheetSection(body, "Material You 动态取色（Android 12+）")
            val dynRow = LinearLayout(this); dynRow.orientation = LinearLayout.HORIZONTAL; dynRow.gravity = Gravity.CENTER_VERTICAL; dynRow.setPadding(dp(12), dp(10), dp(12), dp(10))
            val dt = tv("跟随系统动态取色", 15f); dynRow.addView(dt, LinearLayout.LayoutParams(0, -2, 1f))
            val sw = makeSwitch(prefs.getBoolean("dynamic", true)) { v -> prefs.edit().putBoolean("dynamic", v).apply(); colors(); uiHandler.post { renderAll(true) } }
            dynRow.addView(sw); body.addView(dynRow, LinearLayout.LayoutParams(-1, -2))
        }
    }

    private fun showSoundDialog() {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(14)); box.background = round(card, 24, stroke)
        box.addView(tv("声音", 18f, true))
        val note = tv("使用 Android 系统文字转语音引擎朗读回答。若设备未安装中文语音包，朗读可能不可用。", 12.5f, false, muted); note.setPadding(0, dp(8), 0, dp(10)); box.addView(note)
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        row.addView(tv("自动朗读新回答", 15f), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(makeSwitch(autoRead) { v -> autoRead = v; prefs.edit().putBoolean("auto_read", v).apply() })
        box.addView(row, LinearLayout.LayoutParams(-1, -2))
        val test = TextView(this); test.text = "试听朗读"; test.textSize = 15f * fontScale; test.typeface = fBold; test.setTextColor(accent); test.setPadding(dp(14), dp(12), dp(14), dp(12)); test.isClickable = true
        test.setOnClickListener { speak("你好，我是豆伴，这是系统语音朗读测试。") }
        box.addView(test)
        val close = TextView(this); close.text = "关闭"; close.textSize = 15f * fontScale; close.typeface = fBold; close.setTextColor(muted); close.gravity = Gravity.END; close.setPadding(dp(14), dp(10), dp(14), dp(10)); close.setOnClickListener { dlg.dismiss() }
        box.addView(close, LinearLayout.LayoutParams(-1, -2))
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.88f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showMemoryDialog() {
        showSheet(0.76f, "长期记忆") { body ->
            sheetNote(body, "跨会话保存在本机；每次对话都会把全部记忆作为系统上下文注入。不限制条数。")
            val input = EditText(this); input.hint = "添加一条长期记忆，例如：我习惯用简洁的中文回答"; input.textSize = 13.5f * fontScale; input.typeface = fReg; input.setTextColor(text); input.setHintTextColor(muted)
            input.background = round(card, 14, stroke); input.setPadding(dp(12), dp(10), dp(12), dp(10)); input.minLines = 2
            body.addView(input, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
            val add = TextView(this); add.text = "添加记忆"; add.textSize = 15f * fontScale; add.typeface = fBold; add.setTextColor(Color.WHITE); add.gravity = Gravity.CENTER
            add.setPadding(dp(14), dp(12), dp(14), dp(12)); add.background = round(accent, 16); add.isClickable = true
            add.setOnClickListener { val v = input.text.toString().trim(); if (v.isEmpty()) return@setOnClickListener; memories.add(v); saveMemories(); closeSheetOn(add); refreshAfterSheet() }
            body.addView(add, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            sheetSection(body, "已保存记忆（${memories.size}）")
            if (memories.isEmpty()) sheetNote(body, "暂无长期记忆")
            memories.forEachIndexed { i, mem ->
                val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(12), dp(10), dp(8), dp(10)); r.background = round(card, 16, stroke)
                val t = tv("• $mem", 13.5f); t.setLineSpacing(dp(2).toFloat(), 1.12f); r.addView(t, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(8) })
                val del = iconBtn("trash", red, 36) { memories.removeAt(i); saveMemories(); closeSheetOn(r); refreshAfterSheet() }; del.layoutParams = LinearLayout.LayoutParams(dp(36), dp(36)); r.addView(del)
                body.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            }
        }
    }

    private fun showSearchDialog() {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.background = round(card, 24, stroke); box.setPadding(dp(18), dp(16), dp(18), dp(16))
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
        head.addView(tv("查找聊天内容", 18f, true), LinearLayout.LayoutParams(0, -2, 1f)); head.addView(iconBtn("close", muted, 36) { dlg.dismiss() })
        box.addView(head, LinearLayout.LayoutParams(-1, -2))
        val input = EditText(this); input.hint = "搜索会话标题或消息内容"; input.textSize = 14.5f * fontScale; input.typeface = fReg; input.setTextColor(text); input.setHintTextColor(muted)
        input.background = round(card, 16, stroke); input.setPadding(dp(12), dp(10), dp(12), dp(10)); input.maxLines = 1
        box.addView(input, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        val resultScroll = ScrollView(this); val results = LinearLayout(this); results.orientation = LinearLayout.VERTICAL; resultScroll.addView(results)
        box.addView(resultScroll, LinearLayout.LayoutParams(-1, 0, 1f).apply { topMargin = dp(10) })
        fun doSearch(q: String) {
            results.removeAllViews(); val query = q.trim().lowercase()
            if (query.isEmpty()) { val tip = tv("输入关键词开始搜索", 13f, false, muted); results.addView(tip); return }
            var count = 0
            for (s in sessions.sortedByDescending { it.updatedAt }) {
                val hitMsgs = s.msgs.filter { it.content.lowercase().contains(query) }
                val titleHit = s.title.lowercase().contains(query)
                if (!titleHit && hitMsgs.isEmpty()) continue
                count++
                val r = LinearLayout(this); r.orientation = LinearLayout.VERTICAL; r.setPadding(dp(12), dp(10), dp(12), dp(10)); r.background = round(card, 16, stroke); r.isClickable = true
                r.setOnClickListener { dlg.dismiss(); selectSession(s) }
                r.addView(tv(s.title, 15f, true))
                val sub = hitMsgs.firstOrNull()?.content?.replace('\n', ' ')?.let { it.take(80) } ?: "${s.msgs.size} 条消息"
                val t = tv(sub, 12f, false, muted); t.setPadding(0, dp(4), 0, 0); r.addView(t)
                results.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            }
            if (count == 0) { val tip = tv("没有找到匹配的聊天内容", 13f, false, muted); tip.setPadding(dp(4), dp(8), 0, 0); results.addView(tip) }
        }
        input.addTextChangedListener(object : TextWatcher { override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}; override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}; override fun afterTextChanged(s: Editable?) { doSearch(s?.toString() ?: "") } })
        doSearch("")
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.94f).toInt(), (dm.heightPixels * 0.72f).toInt()); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showDefaultModeDialog() {
        showSheet(0.4f, "默认开启模式") { body ->
            addSheetRow(body, "工作", "默认以工作模式创建新对话", defaultMode == "work") { defaultMode = "work"; savePreferences(); closeSheetOn(body); refreshAfterSheet() }
            addSheetRow(body, "对话", "默认以普通对话模式创建新对话", defaultMode == "chat") { defaultMode = "chat"; savePreferences(); closeSheetOn(body); refreshAfterSheet() }
        }
    }

    private fun showWorkSettingsDialog() {
        showSheet(0.58f, "工作模式设置") { body ->
            sheetSection(body, "新会话默认配置")
            addSheetRow(body, "默认工作模式", if (defaultMode == "work") "工作 · 本机" else "对话") { openAfterClose(body) { showDefaultModeDialog() } }
            addSheetRow(body, "默认推理强度", REASON_LEVELS[defaultReasoningIdx]) {
                val next = (defaultReasoningIdx + 1) % REASON_LEVELS.size; defaultReasoningIdx = next; savePreferences(); closeSheetOn(body); refreshAfterSheet()
            }
            addSheetRow(body, "默认权限预设", PERMISSION_LIST[defaultPermissionIdx].name) {
                val next = (defaultPermissionIdx + 1) % PERMISSION_LIST.size; defaultPermissionIdx = next; savePreferences(); closeSheetOn(body); refreshAfterSheet()
            }
            addSheetRow(body, "默认项目", "新会话默认不指定项目") { openAfterClose(body) { showInfoDialog("默认项目", "新会话默认不指定项目；创建会话后可在输入栏上方「选择项目」中为当前会话关联项目。") } }
            sheetNote(body, "以上默认值仅作用于新创建的会话；已有会话保留各自的模型、推理强度、权限与项目设置。")
        }
    }

    private fun showFollowBehaviorDialog() {
        showSheet(0.52f, "多条消息跟进行为") { body ->
            for ((name, desc) in listOf("引导" to "回答生成中发送的新消息加入引导队列，当前回答完成后继续", "排队" to "回答生成中发送的新消息进入发送队列，依次处理", "打断" to "发送新消息时立即停止当前生成，转而回答新问题")) addSheetRow(body, name, desc, followBehavior == name) {
                followBehavior = name; prefs.edit().putString("follow_behavior", name).apply(); closeSheetOn(body); refreshAfterSheet()
            }
        }
    }

    private fun showEnterBehaviorDialog() {
        showSheet(0.4f, "键盘回车键行为") { body ->
            for ((name, desc) in listOf("换行" to "按回车键在输入框内换行", "发送" to "按回车键直接发送消息")) addSheetRow(body, name, desc, enterBehavior == name) {
                enterBehavior = name; prefs.edit().putString("enter_behavior", name).apply(); closeSheetOn(body); refreshAfterSheet()
            }
        }
    }

    private fun showContentSettings() {
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(14)); box.background = round(card, 24, stroke)
        box.addView(tv("内容生成与产物设置", 18f, true))
        val note = tv("自定义指令会作为系统提示注入到每次新请求中，用于约束回答风格与产物格式。", 12.5f, false, muted); note.setPadding(0, dp(8), 0, dp(10)); box.addView(note)
        val input = EditText(this); input.setText(customInstruction); input.hint = "例如：回答尽量简洁，先给结论，代码使用 Kotlin 并附带说明"; input.textSize = 14f * fontScale; input.typeface = fReg; input.setTextColor(text); input.setHintTextColor(muted)
        input.background = round(card, 14, stroke); input.setPadding(dp(12), dp(10), dp(12), dp(10)); input.minLines = 4; input.gravity = Gravity.TOP or Gravity.START
        box.addView(input, LinearLayout.LayoutParams(-1, -2))
        val export = TextView(this); export.text = "导出全部会话为文本"; export.textSize = 14.5f * fontScale; export.typeface = fBold; export.setTextColor(accent); export.setPadding(dp(2), dp(12), 0, dp(4)); export.isClickable = true
        export.setOnClickListener { shareSessions() }
        box.addView(export)
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.END
        val cancel = TextView(this); cancel.text = "取消"; cancel.textSize = 15f * fontScale; cancel.setTextColor(muted); cancel.typeface = fBold; cancel.setPadding(dp(14), dp(12), dp(14), dp(10)); cancel.setOnClickListener { dlg.dismiss() }
        val ok = TextView(this); ok.text = "保存"; ok.textSize = 15f * fontScale; ok.setTextColor(accent); ok.typeface = fBold; ok.setPadding(dp(16), dp(12), dp(12), dp(10)); ok.setOnClickListener {
            customInstruction = input.text.toString().trim(); prefs.edit().putString("custom_instruction", customInstruction).apply(); dlg.dismiss(); Toast.makeText(this, "已保存自定义指令", Toast.LENGTH_SHORT).show()
        }
        row.addView(cancel); row.addView(ok); box.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.92f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showStorageDialog() {
        val dataBytes = prefsAllTextSize()
        val msg = "会话数量：${sessions.size}\n消息总数：${sessions.sumOf { it.msgs.size }}\n项目数量：${projects.size}\n长期记忆：${memories.size} 条\n本地记录：${formatBytes(dataBytes)}\n缓存占用：${cacheSizeText()}\n\n所有数据保存在本机应用私有目录，不包含任何云端资料库。"
        val dlg = Dialog(this); dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(22), dp(20), dp(22), dp(14)); box.background = round(card, 24, stroke)
        box.addView(tv("资料库存储", 18f, true))
        val body = tv(msg, 14f, false, text); body.setLineSpacing(dp(3).toFloat(), 1.15f); body.setPadding(0, dp(12), 0, dp(10)); box.addView(body)
        val b1 = TextView(this); b1.text = "清理缓存"; b1.textSize = 14.5f * fontScale; b1.typeface = fBold; b1.setTextColor(accent); b1.setPadding(dp(2), dp(8), 0, dp(8)); b1.isClickable = true
        b1.setOnClickListener { dlg.dismiss(); clearCacheWithConfirm() }; box.addView(b1)
        val b2 = TextView(this); b2.text = "清空全部聊天记录"; b2.textSize = 14.5f * fontScale; b2.typeface = fBold; b2.setTextColor(red); b2.setPadding(dp(2), dp(8), 0, dp(8)); b2.isClickable = true
        b2.setOnClickListener { dlg.dismiss(); showConfirmDialog("清空全部聊天记录", "将删除所有会话与消息记录，此操作不可恢复。", "全部清空") { sessions.clear(); newSession(renderNow = false); saveSessions(); renderAll(false) } }
        box.addView(b2)
        val close = TextView(this); close.text = "关闭"; close.textSize = 15f * fontScale; close.typeface = fBold; close.setTextColor(muted); close.gravity = Gravity.END; close.setPadding(dp(14), dp(10), dp(14), dp(8)); close.isClickable = true; close.setOnClickListener { dlg.dismiss() }
        box.addView(close, LinearLayout.LayoutParams(-1, -2))
        dlg.setContentView(box); dlg.show(); val dm = resources.displayMetrics
        dlg.window?.setLayout((dm.widthPixels * 0.9f).toInt(), ViewGroup.LayoutParams.WRAP_CONTENT); dlg.window?.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    }

    private fun showArchivedDialog() {
        showSheet(0.68f, "已归档内容") { body ->
            val list = sessions.filter { it.archived }.sortedByDescending { it.updatedAt }
            if (list.isEmpty()) sheetNote(body, "暂无已归档会话")
            for (s in list) {
                val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(12), dp(10), dp(8), dp(10)); r.background = round(card, 16, stroke)
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(tv(s.title, 15f, true)); val sub = tv("${s.msgs.size} 条消息", 11.5f, false, muted); sub.setPadding(0, dp(4), 0, 0); col.addView(sub)
                r.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
                val restore = TextView(this); restore.text = "恢复"; restore.textSize = 13.5f * fontScale; restore.typeface = fBold; restore.setTextColor(accent); restore.setPadding(dp(10), dp(8), dp(10), dp(8)); restore.isClickable = true
                restore.setOnClickListener { s.archived = false; s.updatedAt = System.currentTimeMillis(); saveSessions(); closeSheetOn(r); refreshAfterSheet() }
                val del = iconBtn("trash", red, 36) { sessions.removeAll { it.id == s.id }; saveSessions(); closeSheetOn(r); refreshAfterSheet() }; del.layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
                r.addView(restore); r.addView(del); body.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            }
        }
    }

    private fun showPrivacyDialog() {
        showInfoDialog("隐私与权限", "权限：仅使用网络访问权限（INTERNET / ACCESS_NETWORK_STATE）用于请求模型接口。\n\n数据：会话、记忆、项目、偏好与 API Key 仅保存在本机应用私有存储，不接入任何统计或广告 SDK。\n\n第三方客户端不索取官方豆包账号密码，也不会读取其他应用数据。")
    }

    private fun showDeviceDialog() {
        val msg = "设备型号：${Build.MANUFACTURER} ${Build.MODEL}\nAndroid 版本：${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\nCPU ABI：${Build.SUPPORTED_ABIS.joinToString(", ")}\n应用版本：$VERSION\n\n“豆包可用设备”在官方客户端中用于多端协同；第三方版本仅展示本机信息，不模拟官方设备列表。"
        showInfoDialog("豆包可用设备", msg)
    }

    private fun showHelpDialog() {
        showInfoDialog("帮助与反馈", "常见问题：\n\n1. 发送消息提示请先填写 API Key：进入「设置 → 接口与账号」配置火山方舟 API Key。\n2. 模型提示未收录：部分官方模型没有公开火山方舟 ID，可在设置页填写 ep- 接入点或自定义模型名。\n3. 回答失败：检查网络、API Key 与账户额度。\n\n第三方 Android 原生客户端，不冒充官方豆包 App。")
    }

    private fun showAboutDialog() {
        showInfoDialog("关于豆包（豆伴）", "豆伴 $VERSION · 第三方 Android 原生客户端（非官方）\n\n界面参考豆包官方手机端的信息架构与交互，使用原生 Kotlin 视图实现，无 WebView、无 Electron。\n\n内嵌思源黑体 Source Han Sans CN；支持 Material You 动态取色、深浅色主题与大圆角卡片。\n\n模型能力通过火山方舟 / OpenAI 兼容接口提供，与官方豆包账号体系相互独立。")
    }

    private fun showSmartDeviceDialog() { showInfoDialog("我的智能设备", "当前未连接任何智能设备。\n\n第三方版本不扫描局域网设备，也不请求蓝牙或定位权限；智能设备管理请使用官方豆包 App。") }

    private fun showLogoutDialog() {
        showMessageDialog("退出登录", "将清除本机保存的 API Key、自定义接入点与接口配置；聊天记录、记忆与项目保留。", positive = "退出并清除", negative = "取消") {
            prefs.edit().remove("key").remove("custom_model").remove("base").apply()
            Toast.makeText(this, "已清除接口凭据", Toast.LENGTH_SHORT).show()
            finishAffinity()
        }
    }

    private fun showApiKeyDialog() {
        val cur = prefs.getString("key", "")?.trim().orEmpty()
        showInputDialog("API Key", "填写火山方舟或兼容接口的 API Key", cur, password = true) { v ->
            prefs.edit().putString("key", v).apply()
            Toast.makeText(this, if (v.isEmpty()) "已清除 API Key" else "API Key 已保存", Toast.LENGTH_SHORT).show()
            renderAll(true)
        }
    }

    private fun showBaseDialog() {
        val cur = prefs.getString("base", "https://ark.cn-beijing.volces.com/api/v3")?.trim().orEmpty()
        showInputDialog("接口地址", "OpenAI 兼容接口根地址，例如 https://ark.cn-beijing.volces.com/api/v3", cur) { v ->
            val url = if (v.isBlank()) "https://ark.cn-beijing.volces.com/api/v3" else v
            if (!url.startsWith("http://") && !url.startsWith("https://")) {
                Toast.makeText(this, "接口地址需要以 http:// 或 https:// 开头", Toast.LENGTH_LONG).show()
                return@showInputDialog
            }
            prefs.edit().putString("base", url.trimEnd('/')).apply()
            Toast.makeText(this, "接口地址已保存", Toast.LENGTH_SHORT).show()
            renderAll(true)
        }
    }

    private fun showCustomModelDialog() {
        val cur = prefs.getString("custom_model", "")?.trim().orEmpty()
        showInputDialog("自定义模型 / 接入点", "填写 ep-… 接入点或兼容接口模型名，留空则自动匹配", cur) { v ->
            prefs.edit().putString("custom_model", v).apply()
            Toast.makeText(this, if (v.isEmpty()) "已恢复自动匹配模型" else "自定义模型已保存", Toast.LENGTH_SHORT).show()
            renderAll(true)
        }
    }

    private fun clearCacheWithConfirm() {
        showConfirmDialog("清理缓存", "当前缓存占用 ${cacheSizeText()}。清理不会删除会话、记忆和 API Key。", "清理") {
            cacheDir.listFiles()?.forEach { it.deleteRecursively() }
            Toast.makeText(this, "缓存已清理", Toast.LENGTH_SHORT).show()
            renderAll(true)
        }
    }

    // ---------------- misc helpers ----------------

    private fun cacheSizeText(): String {
        val bytes = dirSize(cacheDir)
        return formatBytes(bytes)
    }

    private fun prefsAllTextSize(): Long {
        var total = 0L
        runCatching { val dir = File(applicationInfo.dataDir, "shared_prefs"); if (dir.exists()) dir.listFiles()?.forEach { total += it.length() } }
        return total
    }

    private fun dirSize(f: File): Long = if (!f.exists()) 0L else if (f.isFile) f.length() else (f.listFiles()?.sumOf { dirSize(it) } ?: 0L)
    private fun formatBytes(bytes: Long): String = if (bytes < 1024 * 1024) String.format(Locale.US, "%.1f KB", bytes / 1024.0) else String.format(Locale.US, "%.1f MB", bytes / 1048576.0)

    private fun copyToClipboard(label: String, text: String) {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText(label, text)); Toast.makeText(this, "已复制到剪贴板", Toast.LENGTH_SHORT).show()
    }

    private fun shareText(text: String) {
        val i = Intent(Intent.ACTION_SEND).apply { type = "text/plain"; putExtra(Intent.EXTRA_TEXT, text) }
        runCatching { startActivity(Intent.createChooser(i, "分享")) }.onFailure { Toast.makeText(this, "没有可用的分享应用", Toast.LENGTH_SHORT).show() }
    }

    private fun shareSessions() {
        val sb = StringBuilder("豆伴会话记录导出\n\n")
        for (s in sessions.sortedByDescending { it.updatedAt }) {
            sb.append("## ").append(s.title).append("\n")
            for (m in s.msgs) sb.append(if (m.role == "user") "用户：" else "助手：").append(m.content).append("\n\n")
        }
        shareText(sb.toString())
    }

    private fun openUrl(url: String) {
        runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }.onFailure { Toast.makeText(this, "无法打开浏览器：${it.message}", Toast.LENGTH_SHORT).show() }
    }

    private fun openRelatedVideo(text: String) {
        val q = text.replace('\n', ' ').take(24)
        val url = "https://www.douyin.com/search/" + URLEncoder.encode(q, "UTF-8")
        openUrl(url)
    }

    private fun initTts() {
        runCatching {
            tts = TextToSpeech(this) { status ->
                ttsReady = status == TextToSpeech.SUCCESS
                if (ttsReady) runCatching { tts?.setLanguage(Locale.SIMPLIFIED_CHINESE) }
            }
        }
    }

    private fun speak(text: String) {
        val engine = tts
        if (engine == null || !ttsReady) { Toast.makeText(this, "系统朗读引擎不可用", Toast.LENGTH_SHORT).show(); return }
        val clean = text.replace(Regex("[#*`>]"), "").take(3000)
        if (Build.VERSION.SDK_INT >= 21) engine.speak(clean, TextToSpeech.QUEUE_FLUSH, null, "douban_tts") else engine.speak(clean, TextToSpeech.QUEUE_FLUSH, null)
    }
}
