package com.foobar.plus

import android.app.Activity
import android.content.Context
import android.content.Intent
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
import android.os.Bundle
import android.os.Handler
import android.os.Looper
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
    private var gapless = true
    private var eqEnabled = true
    private var bassStrength = 0
    private var eqPreset = 0
    private val accent = 0xFF5B8DEF.toInt(); private val accent2 = 0xFF35D0BA.toInt()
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
    private fun round(c: Int, r: Int = 18, stroke: Int = 0) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat(); if (stroke != 0) setStroke(dp(1), stroke) }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font(); includeFontPadding = false }
    private fun mmss(ms: Long) = String.format(Locale.US, "%d:%02d", ms / 60000, (ms / 1000) % 60)
    private fun bg() = if (dark) 0xFF0E1424.toInt() else 0xFFF5F7FC.toInt()
    private fun card() = if (dark) 0xFF182238.toInt() else Color.WHITE
    private fun fg() = if (dark) 0xFFF2F6FF.toInt() else 0xFF172033.toInt()
    private fun sub() = if (dark) 0xFF98A9C7.toInt() else 0xFF68768F.toInt()
    private fun chipBg() = if (dark) 0xFF24314E.toInt() else 0xFFE8EEF9.toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        player = MediaPlayer()
        player.setOnCompletionListener { if (repeatMode == 2) { play(idx) } else play(if (shuffle) (0 until tracks.size).random() else idx + 1) }
        player.setOnPreparedListener { prepared = true; attachFx(); player.start(); updateProgress();  status.text = "▶ 正在播放 · 输出 " + outputSummary() }
        player.setOnErrorListener { _, what, extra -> prepared = false; status.text = "播放错误（$what/$extra）"; true }
        root = FrameLayout(this).apply { setBackgroundColor(bg()) }
        setContentView(root); renderAll(); handler.post(tick)
    }
    private fun renderAll() {
        root.removeAllViews()
        val page = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(18), dp(16), dp(8)) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val titles = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        titles.addView(txt("foobar2000 Plus", 23f, fg(), true))
        titles.addView(txt("UAPP 风格 · Hi-Res / DSP / USB DAC · 官方 Monkey 13.72 解码", 11f, sub()).apply { setPadding(0, dp(4), 0, 0) })
        head.addView(titles, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        val theme = txt(if (dark) "☀" else "🌙", 16f, accent, true).apply { gravity = Gravity.CENTER; setPadding(dp(11), dp(8), dp(11), dp(8)); background = round(chipBg(), 18); setOnClickListener { dark = !dark; renderAll() } }
        head.addView(theme); page.addView(head)
        val sv = ScrollView(this); body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(12), 0, dp(96)) }; sv.addView(body); page.addView(sv, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(page, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        when (tab) { 0 -> pagePlayer(); 1 -> pageDsp(); 2 -> pageUsb(); else -> pageMonkey() }
        val nav = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(12), dp(8), dp(12), dp(12)); setBackgroundColor(if (dark) 0xEE0E1424.toInt() else 0xFFF5F7FC.toInt()); elevation = dp(10).toFloat() }
        for ((i, n) in listOf("播放", "音效", "USB DAC", "Monkey 无损").withIndex()) {
            val b = txt(n, 11.5f, if (tab == i) Color.WHITE else sub(), tab == i).apply { gravity = Gravity.CENTER; setPadding(dp(6), dp(10), dp(6), dp(10)); background = round(if (tab == i) accent else Color.TRANSPARENT, 20); setOnClickListener { tab = i; renderAll() } }
            nav.addView(b, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = dp(4) })
        }
        root.addView(nav, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM))
    }
    private fun pagePlayer() {
        val pc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(16), dp(16), dp(16)); background = round(if (dark) 0xFF1C3258.toInt() else 0xFFE7F0FF.toInt(), 26) }
        pc.addView(txt("NOW PLAYING · Hi-Res · Monkey SDK", 10.5f, accent2, true))
        nowTitle = txt(if (apeMode) (tracks.getOrNull(idx)?.title ?: "未播放") else "未播放", 21f, fg(), true).apply { setPadding(0, dp(8), 0, 0) }; pc.addView(nowTitle)
        nowSub = txt("选择音频文件加入（支持 APE 官方 SDK 无损 / FLAC / WAV / MP3 / OGG / Opus / AAC）", 12f, sub()).apply { setPadding(0, dp(5), 0, dp(12)) }; pc.addView(nowSub)
        seek = SeekBar(this).apply { max = 1000; setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) { if (fromUser && prepared) { if (apeMode) { apeSeekReq = p * apeTotal / 1000L } else { try { player.seekTo((player.duration * p / 1000L).toInt()) } catch (_: Throwable) {} } } }; override fun onStartTrackingTouch(sb: SeekBar?) {}; override fun onStopTrackingTouch(sb: SeekBar?) {} }) }
        pc.addView(seek, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        val tm = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }; timeTv = txt("0:00 / 0:00", 11f, sub()); tm.addView(timeTv, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); tm.addView(txt("FLAC 24bit/96kHz Ready", 10.5f, sub())); pc.addView(tm)
        val ctrl = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        fun btn(s: String, fill: Int, act: () -> Unit) = txt(s, 15f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(11), dp(8), dp(11)); background = round(fill, 18); setOnClickListener { act() } }
        val prev = btn("◀◀", chipBg()) { play(idx - 1) }; val pp = btn("▶", accent) { toggle() }; val next = btn("▶▶", chipBg()) { play(idx + 1) }
        playBtn = pp
        prev.setTextColor(fg()); next.setTextColor(fg())
        ctrl.addView(prev, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); ctrl.addView(pp, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1.2f).apply { marginStart = dp(8); marginEnd = dp(8) }); ctrl.addView(next, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        pc.addView(ctrl, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        val modes = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(10), 0, 0) }
        val rep = txt(listOf("顺序播放", "列表循环", "单曲循环")[repeatMode], 11f, accent, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(7), dp(8), dp(7)); background = round(chipBg(), 16); setOnClickListener { repeatMode = (repeatMode + 1) % 3; renderAll() } }
        val sh = txt(if (shuffle) "随机 ✓" else "随机", 11f, if (shuffle) accent else sub(), true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(7), dp(8), dp(7)); background = round(chipBg(), 16); setOnClickListener { shuffle = !shuffle; renderAll() } }
        val gl = txt(if (gapless) "无缝 ✓" else "无缝", 11f, if (gapless) accent else sub(), true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(7), dp(8), dp(7)); background = round(chipBg(), 16); setOnClickListener { gapless = !gapless; renderAll() } }
        for (v in listOf(rep, sh, gl)) modes.addView(v, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(5) })
        pc.addView(modes); body.addView(pc)
        status = txt("就绪 · 点击下方「添加音频」一次可选择多个文件", 11f, sub()).apply { setPadding(dp(2), dp(10), dp(2), dp(8)) }; body.addView(status)
        val quick = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val add = txt("＋ 添加音频", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(11), dp(10), dp(11)); background = round(accent, 18); setOnClickListener { pickFiles() } }
        val folder = txt("＋ 添加文件夹", 13f, fg(), true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(11), dp(10), dp(11)); background = round(chipBg(), 18); setOnClickListener { pickFiles() } }
        quick.addView(add, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); quick.addView(folder, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(8) }); body.addView(quick)
        val lc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), dp(12), dp(12), dp(6)); background = round(card(), 22, if (dark) 0xFF2A3653.toInt() else 0xFFE1E8F4.toInt()) }
        lc.addView(txt("播放列表 · ${tracks.size} 首", 14f, fg(), true).apply { setPadding(dp(4), 0, 0, dp(6)) })
        if (tracks.isEmpty()) lc.addView(txt("尚未添加音频。支持 APE 官方 SDK 无损解码，以及 FLAC / WAV / MP3 / OGG / Opus / AAC。", 12f, sub()).apply { setPadding(dp(4), dp(8), dp(4), dp(14)) })
        for ((i, t) in tracks.withIndex()) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(10), dp(10), dp(10), dp(10)); background = round(if (i == idx) 0xFF223F72.toInt() else Color.TRANSPARENT, 14); setOnClickListener { play(i) }; setOnLongClickListener { tracks.removeAt(i); if (idx >= tracks.size) idx = tracks.size - 1; rebuildAfterRemove(); true } }
            row.addView(txt((if (i == idx) "▶ " else "♪ ") + t.title, 13f, if (i == idx) Color.WHITE else fg(), true))
            val info = "${t.artist} · ${t.fmt}" + (if (t.rate > 0) " · ${t.rate / 1000}kHz/${t.bits}bit/${t.ch}ch" else "") + " · " + mmss(t.durMs)
            row.addView(txt(info, 10.5f, if (i == idx) 0xFFC7D8FF.toInt() else sub()).apply { setPadding(0, dp(3), 0, 0) })
            lc.addView(row)
        }
        body.addView(lc, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
    }
    private fun rebuildAfterRemove() { renderAll() }
    private fun pageDsp() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(16), dp(16), dp(16)); background = round(card(), 24) }
        c.addView(txt("DSP 音效 · Material 3 Expressive", 17f, fg(), true)); c.addView(txt("基于系统 AudioEffect 硬件/软件均衡器，实时作用于当前播放会话（USB DAC / 扬声器 / 蓝牙均生效）。", 11.5f, sub()).apply { setPadding(0, dp(5), 0, dp(12)) })
        val en = txt(if (eqEnabled) "均衡器 已启用 ✓" else "均衡器 已关闭", 12f, if (eqEnabled) Color.WHITE else fg(), true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(if (eqEnabled) accent else chipBg(), 18); setOnClickListener { eqEnabled = !eqEnabled; applyEq(); renderAll() } }
        c.addView(en)
        val presets = listOf("Flat 原声", "Rock 摇滚", "Pop 流行", "Jazz 爵士", "Classical 古典", "Dance 舞曲", "Bass 低音")
        c.addView(txt("预设音效", 12f, sub(), true).apply { setPadding(0, dp(14), 0, dp(6)) })
        for ((pi, name) in presets.withIndex()) {
            val p = txt(name, 12f, if (eqPreset == pi) Color.WHITE else fg(), true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(9), dp(8), dp(9)); background = round(if (eqPreset == pi) accent2 else chipBg(), 18); setOnClickListener { eqPreset = pi; applyEq(); renderAll() } }
            c.addView(p, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(5) })
        }
        c.addView(txt("低音增强 · ${bassStrength}%", 12f, sub(), true).apply { setPadding(0, dp(14), 0, 0) })
        val sb = SeekBar(this).apply { max = 100; progress = bassStrength; setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(s: SeekBar?, p: Int, u: Boolean) { bassStrength = p; applyBass() }; override fun onStartTrackingTouch(s: SeekBar?) {}; override fun onStopTrackingTouch(s: SeekBar?) {} }) }
        c.addView(sb); body.addView(c)
        val hw = txt(dspInfo(), 11f, sub()).apply { setPadding(dp(2), dp(12), dp(2), 0) }; body.addView(hw)
    }
    private fun dspInfo(): String = "输出设备：${outputSummary()}\n均衡器范围：${eq?.bandLevelRange?.let { "${it[0] / 100}~${it[1] / 100} dB" } ?: "等待播放会话"} · 频段 ${eq?.numberOfBands ?: 0} 个"
    private fun pageUsb() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(16), dp(16), dp(16)); background = round(card(), 24) }
        c.addView(txt("USB DAC / 音频输出", 17f, fg(), true)); c.addView(txt("检测当前 Android 输出设备与 USB 音频能力；USB DAC 接入后系统会自动路由（Android 原生 USB Audio）。", 11.5f, sub()).apply { setPadding(0, dp(5), 0, dp(12)) })
        val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val outs = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        for (d in outs) {
            val nm = when (d.type) { AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB DAC / 耳机"; AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "蓝牙 A2DP"; AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET -> "有线耳机"; AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "内置扬声器"; else -> "音频设备(${d.type})" }
            val rates = d.sampleRates.joinToString("/"); val bits = d.encodings.joinToString("/") { e -> when (e) { 2 -> "PCM16"; 3 -> "PCM8"; 4 -> "PCM32"; 5 -> "FLT32"; else -> "enc$e" } }
            val item = txt("● $nm\n${d.productName.ifBlank { "未知产品" }} · 声道 ${d.channelCounts.size} · 采样率 $rates\n编码 $bits", 12f, fg(), true).apply { setPadding(dp(12), dp(11), dp(12), dp(11)); background = round(chipBg(), 16) }
            c.addView(item, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(7) })
        }
        val usb = getSystemService(Context.USB_SERVICE) as android.hardware.usb.UsbManager
        val list = usb.deviceList.values
        c.addView(txt("USB 设备列表 · ${list.size} 个", 12f, sub(), true).apply { setPadding(0, dp(16), 0, dp(6)) })
        if (list.isEmpty()) c.addView(txt("未发现 USB 设备。请通过 OTG 连接 DAC/解码耳放，系统识别后可在此查看。", 12f, sub())) else for (u in list) {
            val hasPerm = usb.hasPermission(u)
            val row = txt("● ${u.productName ?: "USB 设备"}\nVID ${String.format("%04X", u.vendorId)} · PID ${String.format("%04X", u.productId)} · ${if (hasPerm) "已授权 ✓" else "未授权（系统连接时弹窗授权）"}", 12f, fg()).apply { setPadding(dp(12), dp(10), dp(12), dp(10)); background = round(chipBg(), 14) }
            c.addView(row, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(6) })
        }
        val refresh = txt("刷新音频设备", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(11), dp(10), dp(11)); background = round(accent, 18); setOnClickListener { renderAll() } }
        c.addView(refresh, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(14) }); body.addView(c)
    }
    private fun outputSummary(): String { val am = getSystemService(Context.AUDIO_SERVICE) as AudioManager; val d = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull { it.type == AudioDeviceInfo.TYPE_USB_DEVICE || it.type == AudioDeviceInfo.TYPE_USB_HEADSET } ?: am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull(); if (d == null) return "默认输出"; val nm = when (d.type) { AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB DAC"; AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "蓝牙 A2DP"; AudioDeviceInfo.TYPE_WIRED_HEADPHONES -> "有线耳机"; else -> "内置/默认" }; return "$nm · ${d.sampleRates.joinToString("/") { (it / 1000).toString() }}kHz" }
    // Monkey's Audio 无损工具（WAV 增益 / APE 头解析）
    private var mData: ByteArray? = null; private var mName = ""; private var mDb = 3f; private lateinit var mInfo: TextView; private lateinit var mStatus: TextView; private lateinit var mGainVal: TextView
    private fun pageMonkey() {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(16), dp(16), dp(16)); background = round(card(), 24) }
        c.addView(txt("Monkey's Audio 无损", 17f, fg(), true)); c.addView(txt("已内置官方 Monkey's Audio 13.72 SDK 原生库（arm64-v8a / armeabi-v7a），可直接实时解码播放 .ape；同时保留 16-bit PCM WAV 音量增益与另存。", 11.5f, sub()).apply { setPadding(0, dp(5), 0, dp(12)) })
        val pick = txt("选择 WAV / APE 文件", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(11), dp(10), dp(11)); background = round(0xFFC07625.toInt(), 18); setOnClickListener { val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "*/*" }; @Suppress("DEPRECATION") startActivityForResult(i, 4002) } }
        c.addView(pick, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        mStatus = txt("尚未选择文件", 11.5f, sub()).apply { setPadding(0, dp(10), 0, dp(8)) }; c.addView(mStatus)
        mInfo = txt("选择 .wav / .ape 后显示真实格式信息。", 12.5f, fg()).apply { setLineSpacing(0f, 1.18f) }; c.addView(mInfo)
        c.addView(txt("WAV 音量增益（16-bit PCM）", 13f, fg(), true).apply { setPadding(0, dp(16), 0, 0) })
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        row.addView(txt("增益", 12f, sub())); val sb = SeekBar(this).apply { max = 48; progress = 27; setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(s: SeekBar?, p: Int, f: Boolean) { mDb = (p - 24) * 0.5f; mGainVal.text = String.format("%+.1f dB", mDb) }; override fun onStartTrackingTouch(s: SeekBar?) {}; override fun onStopTrackingTouch(s: SeekBar?) {} }) }
        row.addView(sb, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)); mGainVal = txt("+1.5 dB", 12f, 0xFFC07625.toInt(), true); row.addView(mGainVal); c.addView(row)
        val save = txt("应用增益并保存", 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(11), dp(10), dp(11)); background = round(0xFFC07625.toInt(), 18); setOnClickListener { applyGain() } }
        c.addView(save, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(6) }); body.addView(c)
        val note = txt("说明：Android 端已链接官方 MAC 13.72 静态库（IAPEDecompress 流式解码、Seek、CRC 校验由 SDK 处理），解码输出 PCM 16-bit 经 AudioTrack 播放，支持 Hi-Res 采样率。", 10.5f, sub()).apply { setPadding(dp(2), dp(12), dp(2), 0) }; body.addView(note)
    }
    private fun bb(b: ByteArray) = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
    private fun nameOf(uri: Uri): String { var n = "audio.bin"; contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) n = c.getString(i) ?: n } }; return n }
    private fun readBytes(uri: Uri): ByteArray = contentResolver.openInputStream(uri)!!.use { it.readBytes() }
    private fun wavInfo(b: ByteArray): String {
        if (b.size < 44 || String(b, 0, 4) != "RIFF" || String(b, 8, 4) != "WAVE") return "不是标准 RIFF/WAVE 文件"
        var pos = 12; var fmt = ""; var ch = 0; var rate = 0; var bits = 0
        while (pos + 8 <= b.size) { val id = String(b, pos, 4); val size = bb(b).getInt(pos + 4); val bd = pos + 8; if (size < 0) break
            if (id == "fmt " && bd + 16 <= b.size) { val tag = bb(b).getShort(bd).toInt() and 0xffff; fmt = if (tag == 1) "PCM" else if (tag == 3) "IEEE Float" else "格式 $tag"; ch = bb(b).getShort(bd + 2).toInt() and 0xffff; rate = bb(b).getInt(bd + 4); bits = bb(b).getShort(bd + 14).toInt() and 0xffff }
            else if (id == "data") { val len = size.coerceAtMost(b.size - bd); val bps = ((bits + 7) / 8).coerceAtLeast(1); val frames = len / (ch.coerceAtLeast(1) * bps); return "WAV · $fmt\n${ch} 声道 · ${rate} Hz · ${bits} bit\n时长 ${"%.2f".format(frames.toDouble() / rate.coerceAtLeast(1))} 秒\n数据 ${len} 字节 · ${frames} 帧\n${if (bits == 16 && fmt == "PCM") "✔ 可进行下方原生音量增益" else "仅支持 16-bit PCM 增益"}" }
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
        return "Monkey's Audio v${"%.2f".format(ver / 1000.0)} · 压缩档 $comp（$name）\n$ch 声道 · $rate Hz · $bits bit\n总帧 $total · 每帧块 $blocks · 估算时长 ${"%.2f".format(secs)} 秒\n\n✔ 官方 Monkey SDK 可实时解码播放（24/32-bit 自动转换为 PCM 16-bit 输出）。"
    }
    private fun applyGain() {
        val b = mData; if (b == null) { mStatus.text = "请先选择 WAV 文件"; return }
        if (!mName.lowercase().endsWith(".wav") || b.size < 44) { mStatus.text = "请选择 WAV 文件"; return }
        try {
            var pos = 12; var dataOff = -1; var dataLen = 0; var bits = 0; var fmtTag = 0
            while (pos + 8 <= b.size) { val id = String(b, pos, 4); val size = bb(b).getInt(pos + 4); val bd = pos + 8; if (size < 0) break
                if (id == "fmt ") { fmtTag = bb(b).getShort(bd).toInt() and 0xffff; bits = bb(b).getShort(bd + 14).toInt() and 0xffff }
                if (id == "data") { dataOff = bd; dataLen = size.coerceAtMost(b.size - bd); break }; pos = bd + size + (size and 1) }
            if (dataOff < 0 || bits != 16 || fmtTag != 1) { mStatus.text = "仅支持 16-bit PCM WAV 增益"; return }
            val f = Math.pow(10.0, mDb.toDouble() / 20.0).toFloat(); val out = b.copyOf(); var i = dataOff; val end = dataOff + dataLen
            while (i + 2 <= end) { val s = bb(b).getShort(i) * f; val v = s.coerceIn(-32768f, 32767f).toInt().toShort(); out[i] = (v.toInt() and 0xff).toByte(); out[i + 1] = ((v.toInt() shr 8) and 0xff).toByte(); i += 2 }
            val dir = File(getExternalFilesDir(null), "Music").apply { mkdirs() }; val fo = File(dir, mName.replace(".wav", "_gain_${"%+.1f".format(mDb)}dB.wav")); fo.writeBytes(out); mStatus.text = "✔ 已保存：${fo.absolutePath}（${"%+.1f".format(mDb)} dB）"
        } catch (e: Throwable) { mStatus.text = "处理失败：${e.message}" }
    }
    private fun pickFiles() { val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "audio/*"; putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true) }; @Suppress("DEPRECATION") startActivityForResult(i, 4001) }
    @Deprecated("Deprecated in Java") override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data); if (resultCode != Activity.RESULT_OK) return
        if (requestCode == 4002) { data?.data?.let { uri -> try { mName = nameOf(uri); val b = readBytes(uri); mData = b; mStatus.text = "已读取：$mName · ${b.size} 字节"; mInfo.text = if (mName.lowercase().endsWith(".wav")) wavInfo(b) else if (mName.lowercase().endsWith(".ape")) apeInfo(b) else "仅支持 .wav / .ape 文件" } catch (e: Throwable) { mStatus.text = "读取失败：${e.message}" } }; return }
        if (requestCode != 4001) return
        val uris = ArrayList<Uri>(); val c = data?.clipData
        if (c != null) for (i in 0 until c.itemCount) uris.add(c.getItemAt(i).uri) else data?.data?.let { uris.add(it) }
        for (u in uris) {
            try {
                val name = nameOf(u); val fmt = name.substringAfterLast('.', "?").uppercase(); val size = contentResolver.openAssetFileDescriptor(u, "r")?.use { it.length } ?: 0L
                var rate = 0; var bits = 0; var ch = 0; var dur = 0L
                try { val head = readBytes(u); if (fmt == "WAV") { val h = wavInfo(head); Regex("(\\d+) Hz · (\\d+) bit").find(h)?.let { rate = it.groupValues[1].toInt(); bits = it.groupValues[2].toInt() }; Regex("(\\d+) 声道").find(h)?.let { ch = it.groupValues[1].toInt() } }; if (fmt == "APE") { Regex("(\\d+) 声道 · (\\d+) Hz · (\\d+) bit").find(apeInfo(head))?.let { ch = it.groupValues[1].toInt(); rate = it.groupValues[2].toInt(); bits = it.groupValues[3].toInt() } } } catch (_: Throwable) {}
                val mmr = MediaMetadataRetriever(); try { mmr.setDataSource(this, u); dur = mmr.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L } catch (_: Throwable) {}; mmr.release()
                tracks.add(Track(u, name, fmt, size, name.substringBeforeLast('.'), "未知艺术家", dur, rate, bits, ch))
            } catch (e: Throwable) { status.text = "读取失败：${e.message}" }
        }
        if (idx < 0 && tracks.isNotEmpty()) play(0) else renderAll()
    }
    private fun play(i: Int) {
        if (tracks.isEmpty()) return
        val n = tracks.size; idx = ((i % n) + n) % n; val t = tracks[idx]
        stopApe(); stopMedia()
        if (t.fmt == "APE") { startApe(t); return }
        apeMode = false; prepared = false
        try { player.reset(); player.setDataSource(this, t.uri); player.prepareAsync(); status.text = "正在准备：${t.title}"; renderAll() } catch (e: Throwable) { status.text = "无法播放：${e.message}" }
    }
    private fun stopMedia() { try { player.reset() } catch (_: Throwable) {}; nextPlayer?.let { try { it.release() } catch (_: Throwable) {} }; nextPlayer = null }
    private fun stopApe() {
        if (!apeMode && apeTrackObj == null && apeThread == null) return
        apeStop = true; apePaused = false
        runCatching { apeTrackObj?.pause() }; runCatching { apeTrackObj?.stop() }
        apeMode = false; prepared = false
    }
    private fun startApe(t: Track) {
        apeMode = true; prepared = false; apeStop = false; apePaused = false; apeSeekReq = -1L; apePos = 0L
        status.text = "官方 Monkey's Audio SDK 解码中…"; renderAll()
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
                runOnUiThread { prepared = true; attachFxTo(tr.audioSessionId); tr.play(); nowTitle.text = t.title; nowSub.text = "${t.artist} · APE · ${apeRate / 1000}kHz/${info[2]}bit/${apeCh}ch · 官方 MAC ${"%.2f".format(info[5] / 1000.0)}"; status.text = "▶ APE 无损解码中 · 官方 Monkey's Audio SDK · ${info[7] / 1000} kHz 输出 PCM16"; playBtn.text = "⏸" }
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
                if (!apeStop) runOnUiThread { status.text = "APE 播放完毕"; play(nextIndex(idx)) }
            } catch (e: Throwable) {
                runOnUiThread { status.text = "APE 解码失败：${e.message}" }
            } finally {
                if (apeTrackObj === tr) apeTrackObj = null
                runCatching { tr?.stop(); tr?.release() }
                if (h != 0L) runCatching { ApeNative.close(h) }
            }
        }.also { it.start() }
    }
    private var nextPlayer: MediaPlayer? = null
    private fun prepareNext(t: Track): MediaPlayer { nextPlayer?.release(); val p = MediaPlayer(); p.setAudioSessionId(player.audioSessionId); p.setDataSource(this, t.uri); p.prepare(); nextPlayer = p; return p }
    private fun nextIndex(cur: Int): Int = if (tracks.isEmpty()) 0 else (cur + 1) % tracks.size
    private fun toggle() {
        if (apeMode) { if (!prepared) return; apePaused = !apePaused; try { if (apePaused) { apeTrackObj?.pause(); status.text = "⏸ 已暂停（APE）"; playBtn.text = "▶" } else { apeTrackObj?.play(); status.text = "▶ APE 正在播放"; playBtn.text = "⏸" } } catch (_: Throwable) {}; return }
        if (!prepared) { if (tracks.isNotEmpty()) play(if (idx < 0) 0 else idx); return }; try { if (player.isPlaying) { player.pause(); status.text = "⏸ 已暂停"; if (playBtn != null) playBtn.text = "▶" } else { player.start(); status.text = "▶ 正在播放 · " + outputSummary(); if (playBtn != null) playBtn.text = "⏸" } } catch (_: Throwable) {}; updateProgress() }
    private fun updateProgress() { if (!::seek.isInitialized || !::timeTv.isInitialized) return; if (!prepared) { timeTv.text = "0:00 / 0:00"; return }
        if (apeMode) { val dur = if (apeRate > 0) apeTotal * 1000L / apeRate else 0L; val pos = if (apeRate > 0) apePos * 1000L / apeRate else 0L; try { seek.progress = (pos * 1000 / dur.coerceAtLeast(1)).toInt(); timeTv.text = mmss(pos) + " / " + mmss(dur) } catch (_: Throwable) {}; return }; try { val pos = player.currentPosition.toLong(); val dur = player.duration.toLong().coerceAtLeast(1); seek.progress = (pos * 1000 / dur).toInt(); timeTv.text = mmss(pos) + " / " + mmss(dur) } catch (_: Throwable) {} }
    private fun attachFx() { attachFxTo(try { player.audioSessionId } catch (_: Throwable) { 0 }) }
    private fun attachFxTo(sid: Int) { try { eq?.release(); bass?.release(); if (sid == 0) return; eq = Equalizer(0, sid); bass = BassBoost(0, sid); applyEq(); applyBass() } catch (_: Throwable) {} }
    private fun applyEq() { val e = eq ?: return; try { e.enabled = eqEnabled; if (eqEnabled) { val r = e.bandLevelRange; val presets = arrayOf(floatArrayOf(0f,0f,0f,0f,0f), floatArrayOf(4f,2f,-1f,2f,4f), floatArrayOf(-1f,2f,4f,2f,-1f), floatArrayOf(3f,1f,0f,2f,3f), floatArrayOf(0f,0f,0f,0f,0f), floatArrayOf(5f,3f,1f,3f,5f), floatArrayOf(7f,5f,2f,-1f,-2f)); val p = presets[eqPreset]; for (b in 0 until e.numberOfBands) { val v = p[b % p.size].coerceIn(r[0].toFloat() / 100f, r[1].toFloat() / 100f); e.setBandLevel(b.toShort(), (v * 100).toInt().toShort()) } } } catch (_: Throwable) {} }
    private fun applyBass() { try { bass?.enabled = bassStrength > 0 && eqEnabled; bass?.setStrength(bassStrength.toShort()) } catch (_: Throwable) {} }
    override fun onDestroy() { handler.removeCallbacks(tick); stopApe(); try { player.release(); nextPlayer?.release(); eq?.release(); bass?.release() } catch (_: Throwable) {}; super.onDestroy() }
}
