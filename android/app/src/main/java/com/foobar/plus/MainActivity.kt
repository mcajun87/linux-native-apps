package com.foobar.plus

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFormat
import android.media.AudioManager
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.media.AudioTrack
import android.media.audiofx.BassBoost
import android.media.audiofx.Equalizer
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.*
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale

class MainActivity : Activity() {
    data class Track(val uri: Uri, val name: String, val fmt: String, val size: Long, val title: String, val artist: String, val durMs: Long, val rate: Int = 0, val bits: Int = 0, val ch: Int = 0)
    private lateinit var player: MediaPlayer
    private var eq: Equalizer? = null
    private var bass: BassBoost? = null
    private val tracks = ArrayList<Track>()
    private var idx = -1
    private var prepared = false
    private var dark = true
    private var tab = 0
    private var repeatMode = 0 // 0 顺序 1 列表循环 2 单曲
    private var shuffle = false
    private var eqEnabled = true
    private var bassStrength = 0
    private var eqPreset = 0
    private val eqPresets = arrayOf(
        floatArrayOf(0f, 0f, 0f, 0f, 0f),       // Flat 原声
        floatArrayOf(4f, 2f, -1f, 2f, 4f),      // Rock 摇滚
        floatArrayOf(-1f, 2f, 4f, 2f, -1f),     // Pop 流行
        floatArrayOf(3f, 1f, 0f, 2f, 3f),       // Jazz 爵士
        floatArrayOf(0f, 0f, 0f, 0f, 0f),       // Classical 古典
        floatArrayOf(5f, 3f, 1f, 3f, 5f),       // Dance 舞曲
        floatArrayOf(7f, 5f, 2f, -1f, -2f)      // Bass 低音
    )
    private val eqPresetNames = listOf("Flat 原声", "Rock 摇滚", "Pop 流行", "Jazz 爵士", "Classical 古典", "Dance 舞曲", "Bass 低音")
    private val bandLevels = FloatArray(8) { 0f }
    private var uiStatus = "就绪 · 点击下方「添加音频」一次可选择多个文件"
    @Volatile private var importToken = 0
    private var trackLimit = 100
    private val supportedExts = setOf("mp3","flac","wav","ape","ogg","opus","aac","m4a","wma","dsf","aiff","alac","wv","mpc","tak","tta","dff")
    private fun setStatus(s: String) { uiStatus = s; if (::status.isInitialized) status.text = s }
    private fun updateNowPlayingUi() {
        if (tab != 0) return
        val t = tracks.getOrNull(idx) ?: return
        if (!prepared && !apeMode) return
        if (::nowTitle.isInitialized) nowTitle.text = t.title
        if (::nowSub.isInitialized) nowSub.text = "${t.artist} · ${t.fmt}" + (if (t.rate > 0) " · ${t.rate / 1000}kHz/${t.bits}bit/${t.ch}ch" else "") + " · ${mmss(t.durMs)}"
        if (::playBtn.isInitialized) {
            val playing = if (apeMode) prepared && !apePaused else prepared && try { player.isPlaying } catch (_: Throwable) { false }
            playBtn.text = if (playing) "⏸" else "▶"
        }
    }

    // Material You 3 动态取色（Android 12+ 从系统壁纸调色板读取 accent 色，低版本回退）
    private var accent = 0xFF5B8DEF.toInt()
    private var accent2 = 0xFF35D0BA.toInt()
    private var onAccent = Color.WHITE
    private var onAccent2 = Color.BLACK
    private var bgC = 0xFF0E1424.toInt()
    private var cardC = 0xFF182238.toInt()
    private var fgC = 0xFFF2F6FF.toInt()
    private var subC = 0xFF98A9C7.toInt()
    private var chipBgC = 0xFF24314E.toInt()
    private var containerC = 0xFF25456B.toInt()
    private var onContainerC = 0xFFE3ECFF.toInt()
    private var surfaceVarC = 0xFF1C2025.toInt()
    private var outlineVarC = 0xFF343A42.toInt()
    private var navC = 0xFF171B20.toInt()
    private lateinit var prefs: android.content.SharedPreferences

    private lateinit var root: FrameLayout; private lateinit var body: LinearLayout
    private lateinit var nowTitle: TextView; private lateinit var nowSub: TextView; private lateinit var seek: SeekBar; private lateinit var timeTv: TextView; private lateinit var status: TextView; private lateinit var playBtn: TextView
    private var apeMode = false
    @Volatile private var apeStop = false
    @Volatile private var apePaused = false
    @Volatile private var apeSeekReq = -1L
    private var apeTrackObj: AudioTrack? = null
    private var apeCh = 2; private var apeRate = 44100; private var apeTotal = 0L; private var apePos = 0L
    private var apeThread: Thread? = null
    private val handler = Handler(Looper.getMainLooper()); private val tick = object : Runnable { override fun run() { updateProgress(); handler.postDelayed(this, 500) } }
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 26, stroke: Int = 0) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat(); if (stroke != 0) setStroke(dp(1), stroke) }
    private fun roundGrad(a: Int, b: Int, r: Int = 32) = GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(a, b)).apply { cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font(); includeFontPadding = false; letterSpacing = 0f }
    private fun mmss(ms: Long) = String.format(Locale.US, "%d:%02d", ms / 60000, (ms / 1000) % 60)
    private fun bg() = bgC
    private fun card() = cardC
    private fun fg() = fgC
    private fun sub() = subC
    private fun chipBg() = chipBgC

    private fun sysColor(name: String, fallback: Int): Int {
        if (Build.VERSION.SDK_INT < 31) return fallback
        return try {
            val id = resources.getIdentifier("system_$name", "color", "android")
            if (id == 0) fallback else getColor(id)
        } catch (_: Throwable) { fallback }
    }
    private fun blend(c: Int, a: Float, base: Int): Int {
        val r = (Color.red(c) * a + Color.red(base) * (1f - a)).toInt().coerceIn(0, 255)
        val g = (Color.green(c) * a + Color.green(base) * (1f - a)).toInt().coerceIn(0, 255)
        val b = (Color.blue(c) * a + Color.blue(base) * (1f - a)).toInt().coerceIn(0, 255)
        return Color.rgb(r, g, b)
    }
    private fun readableOn(c: Int): Int {
        val lum = 0.299f * Color.red(c) + 0.587f * Color.green(c) + 0.114f * Color.blue(c)
        return if (lum > 165f) 0xFF101418.toInt() else Color.WHITE
    }
    private fun refreshPalette() {
        if (dark) {
            accent = sysColor("accent1_200", 0xFFA8C7FA.toInt())
            accent2 = sysColor("accent2_200", 0xFF9AD0C8.toInt())
            onAccent = readableOn(accent)
            onAccent2 = readableOn(accent2)
            bgC = blend(accent, 0.07f, 0xFF0D1014.toInt())
            cardC = blend(accent, 0.10f, 0xFF171B20.toInt())
            surfaceVarC = blend(accent, 0.17f, 0xFF1C2025.toInt())
            navC = blend(accent, 0.12f, 0xFF15191E.toInt())
            containerC = sysColor("accent1_700", 0xFF25456B.toInt())
            onContainerC = blend(accent, 0.25f, 0xFFF2F5FA.toInt())
            chipBgC = surfaceVarC
            outlineVarC = blend(accent, 0.36f, 0xFF39404A.toInt())
            fgC = blend(accent, 0.10f, 0xFFF2F5FA.toInt())
            subC = blend(accent, 0.38f, 0xFFA9B1BC.toInt())
        } else {
            accent = sysColor("accent1_600", 0xFF415F91.toInt())
            accent2 = sysColor("accent2_600", 0xFF3C6B64.toInt())
            onAccent = readableOn(accent)
            onAccent2 = readableOn(accent2)
            bgC = blend(accent, 0.07f, 0xFFF7F8FA.toInt())
            cardC = blend(accent, 0.035f, 0xFFFFFFFF.toInt())
            surfaceVarC = blend(accent, 0.13f, 0xFFF1F3F7.toInt())
            navC = blend(accent, 0.09f, 0xFFFFFFFF.toInt())
            containerC = sysColor("accent1_100", 0xFFDCE7FF.toInt())
            onContainerC = blend(accent, 0.45f, 0xFF12203A.toInt())
            chipBgC = surfaceVarC
            outlineVarC = blend(accent, 0.24f, 0xFFD4D8DE.toInt())
            fgC = blend(accent, 0.12f, 0xFF14181E.toInt())
            subC = blend(accent, 0.36f, 0xFF5B626C.toInt())
        }
    }
    private fun styleWindow() {
        window.statusBarColor = bgC
        window.navigationBarColor = bgC
        var flags = window.decorView.systemUiVisibility
        flags = if (dark) flags and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv() else flags or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
        if (Build.VERSION.SDK_INT >= 26) {
            flags = if (dark) flags and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv() else flags or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        }
        window.decorView.systemUiVisibility = flags
    }
    private fun pill(text: String, selected: Boolean, onClick: () -> Unit): TextView = txt(text, 12f, if (selected) onContainerC else fgC, selected).apply {
        gravity = Gravity.CENTER
        setPadding(dp(14), dp(9), dp(14), dp(9))
        background = if (selected) round(containerC, 22) else round(surfaceVarC, 22, outlineVarC)
        setOnClickListener { onClick() }
    }
    private fun tintSeek(sb: SeekBar) {
        sb.progressTintList = ColorStateList.valueOf(accent)
        sb.thumbTintList = ColorStateList.valueOf(accent)
        sb.progressBackgroundTintList = ColorStateList.valueOf(blend(accent, 0.24f, surfaceVarC))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        prefs = getSharedPreferences("foobar_plus_ui", MODE_PRIVATE)
        dark = prefs.getBoolean("dark", (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES)
        tab = prefs.getInt("tab", 0).coerceIn(0, 3)
        refreshPalette(); styleWindow()
        player = MediaPlayer()
        status = TextView(this); playBtn = TextView(this); nowTitle = TextView(this); nowSub = TextView(this)
        player.setOnCompletionListener { advanceAfterCompletion() }
        player.setOnPreparedListener { prepared = true; attachFx(); player.start(); updateProgress(); setStatus("▶ 正在播放 · 输出 " + outputSummary()); updateNowPlayingUi() }
        player.setOnErrorListener { _, what, extra -> prepared = false; setStatus("播放错误（$what/$extra）"); updateNowPlayingUi(); true }
        root = FrameLayout(this).apply { setBackgroundColor(bg()) }
        setContentView(root); renderAll(); handler.post(tick)
    }
    private fun renderAll() {
        root.removeAllViews(); root.setBackgroundColor(bg())
        val page = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(16), dp(18), 0) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val titles = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        titles.addView(txt("foobar2000 Plus", 26f, fg(), true))
        titles.addView(txt("Material You 3 · M3 Expressive · Hi-Res / DSP / Monkey 无损", 11f, sub()).apply { setPadding(0, dp(5), 0, 0) })
        head.addView(titles, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        val theme = txt(if (dark) "☀" else "🌙", 17f, fg(), true).apply {
            gravity = Gravity.CENTER
            background = round(surfaceVarC, 24, outlineVarC)
            setOnClickListener { dark = !dark; prefs.edit().putBoolean("dark", dark).apply(); refreshPalette(); styleWindow(); renderAll() }
        }
        head.addView(theme, LinearLayout.LayoutParams(dp(46), dp(46)))
        page.addView(head)
        val sv = ScrollView(this).apply { isVerticalScrollBarEnabled = false; clipToPadding = false }
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(14), 0, dp(112)) }
        sv.addView(body); page.addView(sv, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(page, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        when (tab) { 0 -> pagePlayer(); 1 -> pageDsp(); 2 -> pageUsb(); else -> pageMonkey() }
        // Material 3 Expressive 悬浮胶囊底部导航
        val navWrap = FrameLayout(this)
        val nav = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(dp(8), dp(8), dp(8), dp(8))
            background = round(navC, 36, outlineVarC)
            elevation = dp(5).toFloat()
        }
        val navItems = listOf(Triple("▶", "播放", 0), Triple("≋", "音效", 1), Triple("⌁", "USB DAC", 2), Triple("◈", "Monkey", 3))
        for ((icon, n, i) in navItems) {
            val item = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER
                setPadding(dp(4), dp(7), dp(4), dp(6))
                background = if (tab == i) round(containerC, 28) else round(Color.TRANSPARENT, 28)
                setOnClickListener { tab = i; prefs.edit().putInt("tab", tab).apply(); renderAll() }
            }
            item.addView(txt(icon, 16f, if (tab == i) onContainerC else subC, true).apply { gravity = Gravity.CENTER })
            item.addView(txt(n, 10.5f, if (tab == i) onContainerC else subC, tab == i).apply { gravity = Gravity.CENTER; setPadding(0, dp(3), 0, 0) })
            nav.addView(item, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = dp(4) })
        }
        navWrap.addView(nav, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply {
            gravity = Gravity.BOTTOM; setMargins(dp(14), 0, dp(14), dp(10))
        })
        root.addView(navWrap, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM))
    }

    private fun pagePlayer() {
        val heroTop = blend(accent, 0.34f, containerC)
        val heroBottom = blend(accent2, 0.22f, cardC)
        val pc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(20), dp(20), dp(18)); background = roundGrad(heroTop, heroBottom, 34) }
        pc.addView(txt("NOW PLAYING · HI-RES · MONKEY SDK", 10.5f, onContainerC, true))
        val curT = tracks.getOrNull(idx)
        val showNow = curT != null && (prepared || apeMode)
        nowTitle = txt(if (showNow) curT!!.title else "未播放", 23f, if (dark) Color.WHITE else fgC, true).apply { setPadding(0, dp(8), 0, 0) }; pc.addView(nowTitle)
        val subText = if (showNow) "${curT!!.artist} · ${curT.fmt}" + (if (curT.rate > 0) " · ${curT.rate / 1000}kHz/${curT.bits}bit/${curT.ch}ch" else "") + " · ${mmss(curT.durMs)}" else "选择音频文件加入（支持 APE 官方 SDK 无损 / FLAC / WAV / MP3 / OGG / Opus / AAC）"
        nowSub = txt(subText, 12f, if (dark) 0xFFD6DEEC.toInt() else subC).apply { setPadding(0, dp(6), 0, dp(14)) }; pc.addView(nowSub)
        seek = SeekBar(this).apply {
            max = 1000; tintSeek(this)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) { if (fromUser && prepared) { if (apeMode) { apeSeekReq = p * apeTotal / 1000L } else { try { player.seekTo((player.duration * p / 1000L).toInt()) } catch (_: Throwable) {} } } }
                override fun onStartTrackingTouch(sb: SeekBar?) {}
                override fun onStopTrackingTouch(sb: SeekBar?) {}
            })
        }
        pc.addView(seek, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        val tm = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        timeTv = txt("0:00 / 0:00", 11f, if (dark) 0xFFD6DEEC.toInt() else subC)
        tm.addView(timeTv, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        tm.addView(txt("FLAC 24bit/96kHz Ready", 10.5f, if (dark) 0xFFD6DEEC.toInt() else subC))
        pc.addView(tm)
        val ctrl = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        fun btn(s: String, fill: Int, tc: Int, h: Int, r: Int, act: () -> Unit) = txt(s, 16f, tc, true).apply {
            gravity = Gravity.CENTER; background = round(fill, r); setOnClickListener { act() }
        }
        val prev = btn("◀◀", surfaceVarC, fgC, 54, 27) { play(idx - 1) }
        val playingNow = if (apeMode) prepared && !apePaused else prepared && try { player.isPlaying } catch (_: Throwable) { false }
        val pp = btn(if (playingNow) "⏸" else "▶", accent, onAccent, 64, 32) { toggle() }
        val next = btn("▶▶", surfaceVarC, fgC, 54, 27) { play(idx + 1) }
        playBtn = pp
        ctrl.addView(prev, LinearLayout.LayoutParams(0, dp(54), 1f))
        ctrl.addView(pp, LinearLayout.LayoutParams(0, dp(64), 1.2f).apply { marginStart = dp(10); marginEnd = dp(10) })
        ctrl.addView(next, LinearLayout.LayoutParams(0, dp(54), 1f))
        pc.addView(ctrl, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        val modes = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(12), 0, 0) }
        val rep = pill(listOf("顺序播放", "列表循环", "单曲循环")[repeatMode], repeatMode != 0) { repeatMode = (repeatMode + 1) % 3; renderAll() }
        val sh = pill(if (shuffle) "随机 ✓" else "随机", shuffle) { shuffle = !shuffle; renderAll() }
        for (v in listOf(rep, sh)) modes.addView(v, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(6) })
        pc.addView(modes); body.addView(pc)
        status = txt(uiStatus, 11f, sub()).apply { setPadding(dp(4), dp(12), dp(4), dp(8)) }; body.addView(status)
        val quick = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val add = txt("＋ 添加音频", 13f, onAccent, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(accent, 26); setOnClickListener { pickFiles() } }
        val folder = txt("＋ 添加文件夹", 13f, fgC, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(surfaceVarC, 26, outlineVarC); setOnClickListener { pickFolder() } }
        quick.addView(add, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); quick.addView(folder, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(10) }); body.addView(quick)
        val lc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(14), dp(14), dp(10)); background = round(card(), 28, outlineVarC) }
        lc.addView(txt("播放列表 · ${tracks.size} 首", 15f, fg(), true).apply { setPadding(dp(4), 0, 0, dp(8)) })
        if (tracks.isEmpty()) lc.addView(txt("尚未添加音频。支持 APE 官方 SDK 无损解码，以及 FLAC / WAV / MP3 / OGG / Opus / AAC。", 12f, sub()).apply { setLineSpacing(0f, 1.25f); setPadding(dp(4), dp(8), dp(4), dp(16)) })
        val shown = minOf(tracks.size, trackLimit)
        for (i in 0 until shown) {
            val t = tracks[i]
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL; setPadding(dp(12), dp(11), dp(12), dp(11))
                background = if (i == idx) round(containerC, 22) else round(Color.TRANSPARENT, 22)
                setOnClickListener { play(i) }
                setOnLongClickListener { tracks.removeAt(i); if (idx >= tracks.size) idx = tracks.size - 1; rebuildAfterRemove(); true }
            }
            row.addView(txt((if (i == idx) "▶ " else "♪ ") + t.title, 13.5f, if (i == idx) onContainerC else fgC, true))
            val info = "${t.artist} · ${t.fmt}" + (if (t.rate > 0) " · ${t.rate / 1000}kHz/${t.bits}bit/${t.ch}ch" else "") + " · " + mmss(t.durMs)
            row.addView(txt(info, 10.5f, if (i == idx) onContainerC else sub()).apply { setPadding(0, dp(4), 0, 0) })
            lc.addView(row, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) })
        }
        if (tracks.size > trackLimit) {
            val more = txt("显示更多（已显示 $shown / 共 ${tracks.size} 首）", 12.5f, onContainerC, true).apply {
                gravity = Gravity.CENTER; setPadding(dp(10), dp(12), dp(10), dp(12)); background = round(containerC, 24)
                setOnClickListener { trackLimit += 100; renderAll() }
            }
            lc.addView(more, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        }
        body.addView(lc, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
    }
    private fun rebuildAfterRemove() { renderAll() }

    private fun pageDsp() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(18)); background = round(card(), 28, outlineVarC) }
        c.addView(txt("DSP 音效", 20f, fg(), true))
        c.addView(txt("Material You 3 · 系统 AudioEffect 均衡器，实时作用于当前播放会话（USB DAC / 扬声器 / 蓝牙均生效）。", 11.5f, sub()).apply { setLineSpacing(0f, 1.2f); setPadding(0, dp(6), 0, dp(14)) })
        val en = pill(if (eqEnabled) "均衡器 已启用 ✓" else "均衡器 已关闭", eqEnabled) { eqEnabled = !eqEnabled; applyEq(); renderAll() }
        c.addView(en, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        c.addView(txt("预设音效 · Tonal 胶囊筛选", 12f, sub(), true).apply { setPadding(0, dp(16), 0, dp(8)) })
        val hs = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false }
        val chips = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for ((pi, name) in eqPresetNames.withIndex()) {
            val ch = pill(name, eqPreset == pi) { eqPreset = pi; applyEq(); renderAll() }
            chips.addView(ch, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(8) })
        }
        if (eqPreset < 0) chips.addView(pill("自定义", true) {}, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        hs.addView(chips); c.addView(hs)
        c.addView(txt("频段增益（手动调节后切换为自定义）", 12f, sub(), true).apply { setPadding(0, dp(16), 0, dp(4)) })
        val nBands = eq?.numberOfBands ?: 5
        val fallbackFreq = arrayOf(60, 230, 910, 3600, 14000)
        val range = try { eq?.bandLevelRange } catch (_: Throwable) { null }
        val minDb = range?.get(0)?.div(100f) ?: -12f
        val maxDb = range?.get(1)?.div(100f) ?: 12f
        for (b in 0 until nBands) {
            val freqLabel = try {
                val mhz = eq?.getCenterFreq(b.toShort()) ?: 0
                if (mhz >= 1_000_000) String.format(Locale.US, "%.1fk", mhz / 1_000_000f) else "${mhz / 1000}Hz"
            } catch (_: Throwable) { if (b < fallbackFreq.size) "${fallbackFreq[b]}Hz" else "频段 ${b + 1}" }
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(3), 0, dp(3)) }
            row.addView(txt(freqLabel, 11f, fg(), true), LinearLayout.LayoutParams(dp(52), LinearLayout.LayoutParams.WRAP_CONTENT))
            val sb = SeekBar(this).apply { max = ((maxDb - minDb) * 10).toInt().coerceAtLeast(10); progress = ((bandLevels[b % bandLevels.size] - minDb) * 10).toInt().coerceIn(0, max); tintSeek(this) }
            val valTv = txt(String.format(Locale.US, "%+.1f dB", bandLevels[b % bandLevels.size]), 10.5f, sub(), true).apply { gravity = Gravity.END }
            sb.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(s: SeekBar?, p: Int, fromUser: Boolean) {
                    if (!fromUser) return
                    val db = minDb + p / 10f
                    bandLevels[b % bandLevels.size] = db
                    valTv.text = String.format(Locale.US, "%+.1f dB", db)
                    eqPreset = -1; applyEq()
                }
                override fun onStartTrackingTouch(s: SeekBar?) {}
                override fun onStopTrackingTouch(s: SeekBar?) {}
            })
            row.addView(sb, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            row.addView(valTv, LinearLayout.LayoutParams(dp(62), LinearLayout.LayoutParams.WRAP_CONTENT))
            c.addView(row)
        }
        body.addView(c)
        val bc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(18)); background = round(card(), 28, outlineVarC) }
        val bassTitle = txt("低音增强 · ${bassStrength}%", 14f, fg(), true); bc.addView(bassTitle)
        bc.addView(txt("BassBoost 硬件/软件低音增强；仅在均衡器启用且强度大于 0 时生效。", 11f, sub()).apply { setPadding(0, dp(5), 0, dp(6)) })
        val bs = SeekBar(this).apply { max = 100; progress = bassStrength; tintSeek(this); setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(s: SeekBar?, p: Int, u: Boolean) { if (u) { bassStrength = p; bassTitle.text = "低音增强 · $p%"; applyBass() } }; override fun onStartTrackingTouch(s: SeekBar?) {}; override fun onStopTrackingTouch(s: SeekBar?) {} }) }
        bc.addView(bs); body.addView(bc, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        val hw = txt(dspInfo(), 11f, sub()).apply { setLineSpacing(0f, 1.25f); setPadding(dp(4), dp(12), dp(4), 0) }; body.addView(hw)
    }
    private fun dspInfo(): String = "输出设备：${outputSummary()}\n均衡器范围：${eq?.bandLevelRange?.let { "${it[0] / 100}~${it[1] / 100} dB" } ?: "等待播放会话"} · 频段 ${eq?.numberOfBands ?: 0} 个\n预设：${if (eqPreset in eqPresetNames.indices) eqPresetNames[eqPreset] else "自定义"}"

    private fun pageUsb() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(18)); background = round(card(), 28, outlineVarC) }
        c.addView(txt("USB DAC / 音频输出", 20f, fg(), true))
        c.addView(txt("检测当前 Android 输出设备与 USB 音频能力；USB DAC 接入后系统会自动路由（Android 原生 USB Audio）。", 11.5f, sub()).apply { setLineSpacing(0f, 1.2f); setPadding(0, dp(6), 0, dp(14)) })
        val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val outs = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        for (d in outs) {
            val nm = when (d.type) { AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB DAC / 耳机"; AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "蓝牙 A2DP"; AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET -> "有线耳机"; AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "内置扬声器"; else -> "音频设备(${d.type})" }
            val rates = d.sampleRates.joinToString("/"); val bits = d.encodings.joinToString("/") { e -> when (e) { 2 -> "PCM16"; 3 -> "PCM8"; 4 -> "PCM32"; 5 -> "FLT32"; else -> "enc$e" } }
            val item = txt("● $nm\n${d.productName.ifBlank { "未知产品" }} · 声道 ${d.channelCounts.size} · 采样率 $rates\n编码 $bits", 12f, fg(), true).apply { setLineSpacing(0f, 1.15f); setPadding(dp(14), dp(12), dp(14), dp(12)); background = round(surfaceVarC, 22, outlineVarC) }
            c.addView(item, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        }
        val usb = getSystemService(Context.USB_SERVICE) as android.hardware.usb.UsbManager
        val list = usb.deviceList.values
        c.addView(txt("USB 设备列表 · ${list.size} 个", 12f, sub(), true).apply { setPadding(0, dp(18), 0, dp(6)) })
        if (list.isEmpty()) c.addView(txt("未发现 USB 设备。请通过 OTG 连接 DAC/解码耳放，系统识别后可在此查看。", 12f, sub()).apply { setLineSpacing(0f, 1.2f) }) else for (u in list) {
            val hasPerm = usb.hasPermission(u)
            val row = txt("● ${u.productName ?: "USB 设备"}\nVID ${String.format("%04X", u.vendorId)} · PID ${String.format("%04X", u.productId)} · ${if (hasPerm) "已授权 ✓" else "未授权（系统连接时弹窗授权）"}", 12f, fg()).apply { setLineSpacing(0f, 1.15f); setPadding(dp(14), dp(11), dp(14), dp(11)); background = round(surfaceVarC, 22, outlineVarC) }
            c.addView(row, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(7) })
        }
        val refresh = txt("刷新音频设备", 13f, onAccent, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(accent, 26); setOnClickListener { renderAll() } }
        c.addView(refresh, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(16) }); body.addView(c)
        body.addView(txt("说明：Android 原生 USB Audio 由系统路由；本应用不声明 USB DAC 独占、Bit-perfect 或 ASIO 能力。", 10.5f, sub()).apply { setPadding(dp(4), dp(10), dp(4), 0) })
    }
    private fun outputSummary(): String { val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager; val d = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull { it.type == AudioDeviceInfo.TYPE_USB_DEVICE || it.type == AudioDeviceInfo.TYPE_USB_HEADSET } ?: am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull(); if (d == null) return "默认输出"; val nm = when (d.type) { AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB DAC"; AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "蓝牙 A2DP"; AudioDeviceInfo.TYPE_WIRED_HEADPHONES -> "有线耳机"; else -> "内置/默认" }; return "$nm · ${d.sampleRates.joinToString("/") { (it / 1000).toString() }}kHz" }

    private var mData: ByteArray? = null; private var mUri: Uri? = null; private var mName = ""; private var mDb = 3f; private var mLevel = 2000; private var mBusy = false; private var mInfoText = "选择 .wav / .ape 后显示真实格式信息。"; private var mStatusText = "尚未选择文件"; private lateinit var mInfo: TextView; private lateinit var mStatus: TextView; private lateinit var mGainVal: TextView
    // Monkey's Audio 压缩 / 解压 / 校验 / 播放（官方 MAC 13.72 SDK）
    private fun levelName(l: Int) = when (l) { 1000 -> "Fast 快速"; 2000 -> "Normal 普通"; 3000 -> "High 高"; 4000 -> "Extra High 超高"; 5000 -> "Insane 疯狂"; else -> "Normal 普通" }
    private fun fmtBytes(n: Long) = when { n >= 1 shl 20 -> String.format(Locale.US, "%.2f MB", n / 1048576.0); n >= 1024 -> String.format(Locale.US, "%.1f KB", n / 1024.0); else -> "$n B" }
    private fun setMonkeyState(s: String) { mStatusText = s; if (::mStatus.isInitialized) mStatus.text = s }
    private fun setMonkeyInfo(s: String) { mInfoText = s; if (::mInfo.isInitialized) mInfo.text = s }
    private fun publishMonkey(src: File, desired: String): File {
        val dir = File(getExternalFilesDir(null), "Music").apply { mkdirs() }
        var out = File(dir, desired)
        if (out.exists()) {
            val base = desired.substringBeforeLast('.', desired)
            val ext = desired.substringAfterLast('.', "")
            var n = 2
            while (out.exists()) { out = File(dir, if (ext.isBlank()) "$base ($n)" else "$base ($n).$ext"); n++ }
        }
        src.inputStream().use { ins -> out.outputStream().use { ins.copyTo(it) } }
        return out
    }
    private fun runMonkeyAction(action: String) {
        if (mBusy) { setMonkeyState("正在处理，请稍候…"); return }
        val uri = mUri ?: run { setMonkeyState("请先选择 WAV / APE 文件"); return }
        val lower = mName.lowercase()
        if (action == "compress" && !lower.endsWith(".wav")) { setMonkeyState("压缩为 APE 需要先选择 .wav 文件"); return }
        if (action != "compress" && !lower.endsWith(".ape")) { setMonkeyState("此操作需要先选择 .ape 文件"); return }
        mBusy = true
        setMonkeyState(when (action) { "compress" -> "正在压缩 WAV → APE（${levelName(mLevel)}）…"; "decompress" -> "正在解压 APE → WAV…"; "verify" -> "正在快速校验…"; else -> "正在完整校验…" })
        Thread {
            try {
                val work = File(cacheDir, "monkey_work").apply { mkdirs(); listFiles()?.forEach { it.delete() } }
                val ext = if (lower.endsWith(".wav")) ".wav" else ".ape"
                val input = File(work, "input$ext")
                contentResolver.openInputStream(uri)!!.use { ins -> input.outputStream().use { ins.copyTo(it) } }
                var outInfo: String? = null
                val msg = when (action) {
                    "compress" -> {
                        val out = File(work, "output.ape")
                        val rc = ApeNative.compress(input.absolutePath, out.absolutePath, mLevel)
                        if (rc != 0) throw RuntimeException("MAC 压缩失败（错误码 $rc）")
                        val dst = publishMonkey(out, mName.substringBeforeLast('.') + ".ape")
                        outInfo = apeInfo(readHead(Uri.fromFile(dst)))
                        val ratio = dst.length() * 100.0 / input.length().coerceAtLeast(1)
                        "✔ WAV → APE 压缩完成\n输出：${dst.absolutePath}\n${fmtBytes(input.length())} → ${fmtBytes(dst.length())} · 压缩比 ${String.format(Locale.US, "%.1f", ratio)}% · ${levelName(mLevel)}"
                    }
                    "decompress" -> {
                        val out = File(work, "output.wav")
                        val rc = ApeNative.decompress(input.absolutePath, out.absolutePath)
                        if (rc != 0) throw RuntimeException("MAC 解压失败（错误码 $rc）")
                        val dst = publishMonkey(out, mName.substringBeforeLast('.') + ".wav")
                        outInfo = wavInfo(readHead(Uri.fromFile(dst)))
                        "✔ APE → WAV 解压完成\n输出：${dst.absolutePath}\n${fmtBytes(input.length())} → ${fmtBytes(dst.length())}"
                    }
                    "verify" -> {
                        val rc = ApeNative.verify(input.absolutePath, false)
                        if (rc != 0) throw RuntimeException("校验失败（错误码 $rc）")
                        "✔ 快速校验通过（头部 + 采样数据 CRC）"
                    }
                    else -> {
                        val rc = ApeNative.verify(input.absolutePath, true)
                        if (rc != 0) throw RuntimeException("校验失败（错误码 $rc）")
                        "✔ 完整校验通过（全部音频块 CRC）"
                    }
                }
                runOnUiThread { mBusy = false; outInfo?.let { setMonkeyInfo(it) }; setMonkeyState(msg) }
            } catch (e: Throwable) {
                runOnUiThread { mBusy = false; setMonkeyState("处理失败：${e.message}") }
            }
        }.start()
    }
    private fun pageMonkey() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(18)); background = round(card(), 28, outlineVarC) }
        c.addView(txt("Monkey's Audio 压缩 / 校验", 20f, fg(), true))
        c.addView(txt("官方 Monkey's Audio 13.72 引擎：WAV → APE 五档压缩、APE → WAV 解压、快速/完整校验；同时支持 .ape 流式解码播放。", 11.5f, fg()).apply { setLineSpacing(0f, 1.22f); setPadding(0, dp(6), 0, dp(14)) })
        val pick = txt("选择 WAV / APE 文件", 13f, onAccent2, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(accent2, 26); setOnClickListener { val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "*/*" }; @Suppress("DEPRECATION") startActivityForResult(i, 4002) } }
        c.addView(pick, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        mStatus = txt(mStatusText, 11.5f, sub()).apply { setLineSpacing(0f, 1.25f); setPadding(dp(2), dp(11), dp(2), dp(8)) }; c.addView(mStatus)
        mInfo = txt(mInfoText, 12.5f, fg()).apply { setLineSpacing(0f, 1.2f); background = round(surfaceVarC, 20, outlineVarC); setPadding(dp(14), dp(12), dp(14), dp(12)) }; c.addView(mInfo)
        c.addView(txt("APE 压缩档位", 12f, sub(), true).apply { setPadding(0, dp(16), 0, dp(8)) })
        val hs = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false }
        val lvlRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for ((lv, nm) in listOf(1000 to "Fast 快速", 2000 to "Normal 普通", 3000 to "High 高", 4000 to "Extra High 超高", 5000 to "Insane 疯狂")) {
            val ch = pill(nm, mLevel == lv) { mLevel = lv; renderAll() }
            lvlRow.addView(ch, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(8) })
        }
        hs.addView(lvlRow); c.addView(hs)
        val compress = txt("压缩 WAV → APE", 13f, onAccent2, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(accent2, 26); setOnClickListener { runMonkeyAction("compress") } }
        c.addView(compress, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(14) })
        val act = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val decomp = txt("解压 APE → WAV", 12.5f, fgC, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(12), dp(8), dp(12)); background = round(surfaceVarC, 26, outlineVarC); setOnClickListener { runMonkeyAction("decompress") } }
        val ver = txt("快速校验", 12.5f, fgC, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(12), dp(8), dp(12)); background = round(surfaceVarC, 26, outlineVarC); setOnClickListener { runMonkeyAction("verify") } }
        act.addView(decomp, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); act.addView(ver, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(8) })
        c.addView(act, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        val fver = txt("完整校验", 12.5f, fgC, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(12), dp(8), dp(12)); background = round(surfaceVarC, 26, outlineVarC); setOnClickListener { runMonkeyAction("fullverify") } }
        c.addView(fver, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        c.addView(txt("输出保存在应用外部 Music 目录；若重名自动加序号，不覆盖已有文件。", 10.5f, sub()).apply { setPadding(0, dp(10), 0, 0) })
        body.addView(c)
        // WAV 音量增益（独立分组卡片）
        val gc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(18)); background = round(card(), 28, outlineVarC) }
        gc.addView(txt("WAV 音量增益（16-bit PCM）", 15f, fg(), true))
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(8), 0, 0) }
        row.addView(txt("增益", 12f, sub()))
        val sb = SeekBar(this).apply { max = 48; progress = ((mDb - (-12f)) / 0.5f).toInt().coerceIn(0, 48); tintSeek(this); setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(s: SeekBar?, p: Int, f: Boolean) { mDb = -12f + p * 0.5f; mGainVal.text = String.format(Locale.US, "%+.1f dB", mDb) }; override fun onStartTrackingTouch(s: SeekBar?) {}; override fun onStopTrackingTouch(s: SeekBar?) {} }) }
        row.addView(sb, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        mGainVal = txt(String.format(Locale.US, "%+.1f dB", mDb), 12f, accent2, true); row.addView(mGainVal); gc.addView(row)
        val save = txt("应用增益并保存 WAV", 13f, onAccent, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(13), dp(10), dp(13)); background = round(accent, 26); setOnClickListener { applyGain() } }
        gc.addView(save, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        body.addView(gc, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        body.addView(txt("说明：WAV → APE、APE → WAV、校验均由官方 MAC 13.72 原生库执行；.ape 播放使用 IAPEDecompress 流式解码 + AudioTrack PCM16 输出。", 10.5f, sub()).apply { setLineSpacing(0f, 1.22f); setPadding(dp(4), dp(12), dp(4), 0) })
    }
    private fun bb(b: ByteArray) = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
    private fun nameOf(uri: Uri): String { var n = "audio.bin"; contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) n = c.getString(i) ?: n } }; return n }
    private fun readBytes(uri: Uri): ByteArray = contentResolver.openInputStream(uri)!!.use { it.readBytes() }
    private fun readHead(uri: Uri, max: Int = 1 shl 20): ByteArray = contentResolver.openInputStream(uri)!!.use { input -> val buf = ByteArray(max); var off = 0; while (off < max) { val n = input.read(buf, off, max - off); if (n <= 0) break; off += n }; buf.copyOf(off) }
    private fun wavInfo(b: ByteArray): String {
        if (b.size < 44 || String(b, 0, 4) != "RIFF" || String(b, 8, 4) != "WAVE") return "不是标准 RIFF/WAVE 文件"
        var pos = 12; var fmt = ""; var ch = 0; var rate = 0; var bits = 0
        while (pos + 8 <= b.size) { val id = String(b, pos, 4); val size = bb(b).getInt(pos + 4); val bd = pos + 8; if (size < 0) break
            if (id == "fmt " && bd + 16 <= b.size) { val tag = bb(b).getShort(bd).toInt() and 0xffff; fmt = if (tag == 1) "PCM" else if (tag == 3) "IEEE Float" else "格式 $tag"; ch = bb(b).getShort(bd + 2).toInt() and 0xffff; rate = bb(b).getInt(bd + 4); bits = bb(b).getShort(bd + 14).toInt() and 0xffff }
            else if (id == "data") { val actual = Integer.toUnsignedLong(size); val bps = ((bits + 7) / 8).coerceAtLeast(1); val frames = actual / (ch.coerceAtLeast(1) * bps); return "WAV · $fmt\n${ch} 声道 · ${rate} Hz · ${bits} bit\n时长 ${"%.2f".format(frames.toDouble() / rate.coerceAtLeast(1))} 秒\n数据 ${actual} 字节 · ${frames} 帧\n${if (bits == 16 && fmt == "PCM") "✔ 可进行下方原生音量增益" else "仅支持 16-bit PCM 增益"}" }
            pos = bd + size + (size and 1) }
        return "未找到 data 数据块"
    }
    private fun apeInfo(b: ByteArray): String {
        if (b.size < 32 || String(b, 0, 4) != "MAC ") return "不是 Monkey's Audio（MAC ）文件"
        val ver = bb(b).getShort(4).toInt() and 0xffff; val comp = bb(b).getShort(6).toInt() and 0xffff; val ch = bb(b).getShort(12).toInt() and 0xffff; val rate = bb(b).getInt(14); val total = bb(b).getInt(18).toLong() and 0xffffffffL; val bits = bb(b).getShort(26).toInt() and 0xffff
        if (total == 0L || rate == 0) return "APE 头部字段无效"
        val name = when (comp) { 1000 -> "Fast"; 2000 -> "Normal"; 3000 -> "High"; 4000 -> "Extra High"; 5000 -> "Insane"; else -> "自定义" }
        val blocks = if (ver >= 3950) 73728L * 4 else if (ver >= 3920) 73728L else 9216L
        val secs = total.toDouble() * blocks / rate
        return "Monkey's Audio v${"%.2f".format(ver / 1000.0)} · 压缩档 $comp（$name）\n$ch 声道 · $rate Hz · $bits bit\n总帧 $total · 每帧块 $blocks · 估算时长 ${"%.2f".format(secs)} 秒\n\n✔ 可实时解码播放（24/32-bit 转 PCM16），也可解压为 WAV / 快速校验 / 完整校验。"
    }
    private fun applyGain() {
        if (mUri == null) { mStatus.text = "请先选择 WAV 文件"; return }
        if (!mName.lowercase().endsWith(".wav")) { mStatus.text = "请选择 WAV 文件"; return }
        try {
            val b = try { readBytes(mUri!!) } catch (e: Throwable) { mStatus.text = "读取 WAV 失败：${e.message}"; return }
            if (b.size < 44) { mStatus.text = "WAV 文件过小或不完整"; return }
            mData = b
            var pos = 12; var dataOff = -1; var dataLen = 0; var bits = 0; var fmtTag = 0
            while (pos + 8 <= b.size) { val id = String(b, pos, 4); val size = bb(b).getInt(pos + 4); val bd = pos + 8; if (size < 0) break
                if (id == "fmt ") { fmtTag = bb(b).getShort(bd).toInt() and 0xffff; bits = bb(b).getShort(bd + 14).toInt() and 0xffff }
                if (id == "data") { dataOff = bd; dataLen = size.coerceAtMost(b.size - bd); break }; pos = bd + size + (size and 1) }
            if (dataOff < 0 || bits != 16 || fmtTag != 1) { mStatus.text = "仅支持 16-bit PCM WAV 增益"; return }
            val f = Math.pow(10.0, mDb.toDouble() / 20.0).toFloat(); val out = b.copyOf(); var i = dataOff; val end = dataOff + dataLen
            while (i + 2 <= end) { val s = bb(b).getShort(i) * f; val v = s.coerceIn(-32768f, 32767f).toInt().toShort(); out[i] = (v.toInt() and 0xff).toByte(); out[i + 1] = ((v.toInt() shr 8) and 0xff).toByte(); i += 2 }
            val dir = File(getExternalFilesDir(null), "Music").apply { mkdirs() }; val fo = File(dir, mName.replace(".wav", "_gain_${"%+.1f".format(mDb)}dB.wav")); fo.writeBytes(out); setMonkeyState("✔ 已保存：${fo.absolutePath}（${"%+.1f".format(mDb)} dB）")
        } catch (e: Throwable) { setMonkeyState("处理失败：${e.message}") }
    }
    private fun pickFiles() { val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "audio/*"; putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true) }; @Suppress("DEPRECATION") startActivityForResult(i, 4001) }
    private fun pickFolder() { val i = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply { addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION) }; @Suppress("DEPRECATION") startActivityForResult(i, 4003) }
    private data class ImportEntry(val uri: Uri, val name: String)
    private fun scanFolderEntries(treeUri: Uri, token: Int): ArrayList<ImportEntry> {
        val out = ArrayList<ImportEntry>()
        val rootId = try { DocumentsContract.getTreeDocumentId(treeUri) } catch (_: Throwable) { return out }
        val stack = java.util.ArrayDeque<String>(); stack.add(rootId)
        val visited = HashSet<String>()
        while (stack.isNotEmpty() && out.size < 1200 && token == importToken) {
            val docId = stack.removeLast()
            if (!visited.add(docId)) continue
            var c: android.database.Cursor? = null
            try {
                val children = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, docId)
                c = contentResolver.query(children, arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_MIME_TYPE, DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)
                while (c != null && c.moveToNext() && out.size < 1200) {
                    val id = c.getString(0) ?: continue
                    val mime = c.getString(1) ?: ""
                    val name = c.getString(2) ?: ""
                    if (mime == DocumentsContract.Document.MIME_TYPE_DIR) { if (!visited.contains(id)) stack.add(id) }
                    else if (name.substringAfterLast('.', "").lowercase() in supportedExts) out.add(ImportEntry(DocumentsContract.buildDocumentUriUsingTree(treeUri, id), name))
                }
            } catch (_: Throwable) {} finally { runCatching { c?.close() } }
        }
        return out
    }
    private fun buildTrack(u: Uri, name: String): Track {
        val fmt = name.substringAfterLast('.', "?").uppercase()
        val size = try { contentResolver.openAssetFileDescriptor(u, "r")?.use { it.length } ?: 0L } catch (_: Throwable) { 0L }
        var rate = 0; var bits = 0; var ch = 0; var dur = 0L
        if (fmt == "WAV") {
            try {
                val h = wavInfo(readHead(u, 65536))
                Regex("(\\d+) Hz · (\\d+) bit").find(h)?.let { rate = it.groupValues[1].toInt(); bits = it.groupValues[2].toInt() }
                Regex("(\\d+) 声道").find(h)?.let { ch = it.groupValues[1].toInt() }
                Regex("时长 ([0-9.]+) 秒").find(h)?.let { dur = (it.groupValues[1].toDouble() * 1000).toLong() }
            } catch (_: Throwable) {}
        } else if (fmt == "APE") {
            try {
                val h = apeInfo(readHead(u, 64))
                Regex("(\\d+) 声道 · (\\d+) Hz · (\\d+) bit").find(h)?.let { ch = it.groupValues[1].toInt(); rate = it.groupValues[2].toInt(); bits = it.groupValues[3].toInt() }
                Regex("估算时长 ([0-9.]+) 秒").find(h)?.let { dur = (it.groupValues[1].toDouble() * 1000).toLong() }
            } catch (_: Throwable) {}
        } else {
            var mmr: MediaMetadataRetriever? = null
            try { mmr = MediaMetadataRetriever(); mmr.setDataSource(this, u); dur = mmr.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L } catch (_: Throwable) {} finally { runCatching { mmr?.release() } }
        }
        return Track(u, name, fmt, size, name.substringBeforeLast('.'), "未知艺术家", dur, rate, bits, ch)
    }
    private fun mergeImported(built: List<Track>, entriesCount: Int, fromFolder: Boolean) {
        val existing = HashSet<Uri>(); for (t in tracks) existing.add(t.uri)
        val before = tracks.size
        for (t in built) if (existing.add(t.uri)) tracks.add(t)
        val added = tracks.size - before
        if (fromFolder && entriesCount == 0) { setStatus("所选文件夹中没有支持的音频文件"); return }
        if (added == 0) { setStatus(if (fromFolder) "文件夹中共 $entriesCount 首音频，均已在播放列表中" else "所选音频均已在播放列表中"); renderAll(); return }
        val capNote = if (fromFolder && entriesCount >= 1200) "（文件夹音频较多，仅导入前 1200 首）" else ""
        setStatus("✔ 已导入 $added 首音频$capNote")
        if (idx < 0 && !prepared && !apeMode) play(0) else renderAll()
    }
    private fun importFolderAsync(treeUri: Uri) {
        val token = ++importToken
        setStatus("正在扫描文件夹…")
        Thread {
            try {
                val entries = scanFolderEntries(treeUri, token)
                if (token != importToken) return@Thread
                entries.sortBy { it.name.lowercase() }
                val built = ArrayList<Track>()
                for ((i, e) in entries.withIndex()) {
                    if (token != importToken) return@Thread
                    built.add(buildTrack(e.uri, e.name))
                    if ((i + 1) % 20 == 0 || i == entries.lastIndex) {
                        val p = i + 1
                        runOnUiThread { if (token == importToken && !isFinishing) setStatus("正在读取音频信息… $p / ${entries.size}") }
                    }
                }
                runOnUiThread { if (token == importToken && !isFinishing) mergeImported(built, entries.size, true) }
            } catch (e: Throwable) {
                runOnUiThread { if (token == importToken && !isFinishing) { setStatus("文件夹扫描失败：${e.message}"); renderAll() } }
            }
        }.start()
    }
    private fun importUrisAsync(uris: List<Uri>) {
        if (uris.isEmpty()) return
        val token = ++importToken
        setStatus("正在读取所选音频…")
        Thread {
            try {
                val built = ArrayList<Track>()
                for ((i, u) in uris.withIndex()) {
                    if (token != importToken) return@Thread
                    built.add(buildTrack(u, nameOf(u)))
                    if ((i + 1) % 20 == 0 || i == uris.lastIndex) {
                        val p = i + 1
                        runOnUiThread { if (token == importToken && !isFinishing) setStatus("正在读取音频信息… $p / ${uris.size}") }
                    }
                }
                runOnUiThread { if (token == importToken && !isFinishing) mergeImported(built, uris.size, false) }
            } catch (e: Throwable) {
                runOnUiThread { if (token == importToken && !isFinishing) { setStatus("读取音频失败：${e.message}"); renderAll() } }
            }
        }.start()
    }
    @Deprecated("Deprecated in Java") override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data); if (resultCode != Activity.RESULT_OK) return
        if (requestCode == 4002) { data?.data?.let { uri -> try {
            mUri = uri; mName = nameOf(uri); val head = readHead(uri); mData = null
            val total = contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: head.size.toLong()
            setMonkeyState("已读取：$mName · $total 字节")
            setMonkeyInfo(if (mName.lowercase().endsWith(".wav")) wavInfo(head) + "\n（完整文件将在压缩/增益时读取）" else if (mName.lowercase().endsWith(".ape")) apeInfo(head) else "仅支持 .wav / .ape 文件")
        } catch (e: Throwable) { mStatus.text = "读取失败：${e.message}" } }; return }
        if (requestCode == 4003) {
            data?.data?.let { importFolderAsync(it) } ?: setStatus("未获取到所选文件夹，请重试")
            return
        }
        if (requestCode != 4001) return
        val uris = ArrayList<Uri>(); val c = data?.clipData
        if (c != null) for (i in 0 until c.itemCount) uris.add(c.getItemAt(i).uri) else data?.data?.let { uris.add(it) }
        importUrisAsync(uris)
    }
    private fun play(i: Int) {
        if (tracks.isEmpty()) return
        val n = tracks.size; idx = ((i % n) + n) % n; val t = tracks[idx]
        stopApe(); stopMedia()
        if (t.fmt == "APE") { startApe(t); return }
        apeMode = false; prepared = false
        try { player.reset(); player.setDataSource(this, t.uri); player.prepareAsync(); setStatus("正在准备：${t.title}"); renderAll() } catch (e: Throwable) { setStatus("无法播放：${e.message}") }
    }
    private fun stopMedia() { try { player.reset() } catch (_: Throwable) {} }
    private fun stopApe() {
        if (!apeMode && apeTrackObj == null && apeThread == null) return
        apeStop = true; apePaused = false
        runCatching { apeTrackObj?.pause() }; runCatching { apeTrackObj?.stop() }
        apeMode = false; prepared = false
    }
    private fun startApe(t: Track) {
        apeMode = true; prepared = false; apeStop = false; apePaused = false; apeSeekReq = -1L; apePos = 0L
        setStatus("官方 Monkey's Audio SDK 解码中…"); renderAll()
        apeThread = Thread {
            var h = 0L; var tr: AudioTrack? = null
            try {
                val f = File(cacheDir, "ape_current_ape"); contentResolver.openInputStream(t.uri)!!.use { input -> f.outputStream().use { input.copyTo(it) } }
                h = ApeNative.open(f.absolutePath)
                if (h == 0L) throw RuntimeException("MAC 打开失败（文件损坏或非 APE）")
                val info = ApeNative.info(h)
                apeCh = info[0].coerceIn(1, 6); apeRate = info[1]; apeTotal = info[3].toLong()
                val chMask = when (apeCh) { 1 -> AudioFormat.CHANNEL_OUT_MONO; 2 -> AudioFormat.CHANNEL_OUT_STEREO; 6 -> AudioFormat.CHANNEL_OUT_5POINT1; else -> AudioFormat.CHANNEL_OUT_STEREO }
                tr = AudioTrack.Builder().setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()).setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(apeRate).setChannelMask(chMask).build()).setTransferMode(AudioTrack.MODE_STREAM).setBufferSizeInBytes(maxOf(apeRate * 2 * 2 / 2, 8192)).build()
                apeTrackObj = tr
                val hand = h
                runOnUiThread { prepared = true; attachFxTo(tr.audioSessionId); tr.play(); nowTitle.text = t.title; nowSub.text = "${t.artist} · APE · ${apeRate / 1000}kHz/${info[2]}bit/${apeCh}ch · 官方 MAC ${"%.2f".format(info[5] / 1000.0)}"; setStatus("▶ APE 无损解码中 · 官方 Monkey's Audio SDK · ${info[7] / 1000} kHz 输出 PCM16"); playBtn.text = "⏸" }
                val buf = ByteArray(2048 * apeCh * 2)
                while (!apeStop) {
                    if (apePaused) { Thread.sleep(20); continue }
                    val sk = apeSeekReq
                    if (sk >= 0) { apeSeekReq = -1; tr.pause(); tr.flush(); ApeNative.seek(hand, sk); apePos = sk; tr.play() }
                    val got = ApeNative.read(hand, buf, 2048)
                    if (got <= 0) break
                    var off = 0; val len = got * apeCh * 2
                    while (off < len && !apeStop) { val w = tr.write(buf, off, len - off); if (w <= 0) break; off += w }
                    apePos += got
                }
                if (!apeStop) runOnUiThread { advanceAfterCompletion() }
            } catch (e: Throwable) {
                runOnUiThread { setStatus("APE 解码失败：${e.message}") }
            } finally {
                if (apeTrackObj === tr) apeTrackObj = null
                runCatching { tr?.stop(); tr?.release() }
                if (h != 0L) runCatching { ApeNative.close(h) }
            }
        }.also { it.start() }
    }
    private fun advanceAfterCompletion() {
        if (tracks.isEmpty()) return
        when {
            repeatMode == 2 -> play(idx)
            shuffle -> play((0 until tracks.size).random())
            idx + 1 < tracks.size -> play(idx + 1)
            else -> { prepared = false; apeMode = false; setStatus("播放列表已播放完毕"); updateNowPlayingUi() }
        }
    }
    private fun toggle() {
        if (apeMode) { if (!prepared) return; apePaused = !apePaused; try { if (apePaused) { apeTrackObj?.pause(); setStatus("⏸ 已暂停（APE）"); playBtn.text = "▶" } else { apeTrackObj?.play(); setStatus("▶ APE 正在播放"); playBtn.text = "⏸" } } catch (_: Throwable) {}; return }
        if (!prepared) { if (tracks.isNotEmpty()) play(if (idx < 0) 0 else idx); return }; try { if (player.isPlaying) { player.pause(); setStatus("⏸ 已暂停"); if (::playBtn.isInitialized) playBtn.text = "▶" } else { player.start(); setStatus("▶ 正在播放 · " + outputSummary()); if (::playBtn.isInitialized) playBtn.text = "⏸" } } catch (_: Throwable) {}; updateProgress() }
    private fun updateProgress() { if (!::seek.isInitialized || !::timeTv.isInitialized) return; if (!prepared) { timeTv.text = "0:00 / 0:00"; return }
        if (apeMode) { val dur = if (apeRate > 0) apeTotal * 1000L / apeRate else 0L; val pos = if (apeRate > 0) apePos * 1000L / apeRate else 0L; try { seek.progress = (pos * 1000 / dur.coerceAtLeast(1)).toInt(); timeTv.text = mmss(pos) + " / " + mmss(dur) } catch (_: Throwable) {}; return }; try { val pos = player.currentPosition.toLong(); val dur = player.duration.toLong().coerceAtLeast(1); seek.progress = (pos * 1000 / dur).toInt(); timeTv.text = mmss(pos) + " / " + mmss(dur) } catch (_: Throwable) {} }
    private fun attachFx() { attachFxTo(try { player.audioSessionId } catch (_: Throwable) { 0 }) }
    private fun attachFxTo(sid: Int) { try { eq?.release(); bass?.release(); if (sid == 0) return; eq = Equalizer(0, sid); bass = BassBoost(0, sid); applyEq(); applyBass() } catch (_: Throwable) {} }
    private fun applyEq() {
        val p = if (eqPreset in eqPresets.indices) eqPresets[eqPreset] else null
        val e = eq
        if (e == null) {
            if (p != null) for (b in bandLevels.indices) bandLevels[b] = p[b % p.size]
            return
        }
        try {
            e.enabled = eqEnabled
            if (eqEnabled) {
                val r = e.bandLevelRange
                for (b in 0 until e.numberOfBands) {
                    val raw = if (p != null) p[b % p.size] else bandLevels[b % bandLevels.size]
                    val v = raw.coerceIn(r[0].toFloat() / 100f, r[1].toFloat() / 100f)
                    bandLevels[b % bandLevels.size] = v
                    e.setBandLevel(b.toShort(), (v * 100).toInt().toShort())
                }
            }
        } catch (_: Throwable) {}
    }
    private fun applyBass() { try { bass?.enabled = bassStrength > 0 && eqEnabled; bass?.setStrength(bassStrength.toShort()) } catch (_: Throwable) {} }
    override fun onDestroy() { importToken++; handler.removeCallbacks(tick); stopApe(); try { player.release(); eq?.release(); bass?.release() } catch (_: Throwable) {}; super.onDestroy() }
}
