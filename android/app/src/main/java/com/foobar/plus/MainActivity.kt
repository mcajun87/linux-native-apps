package com.foobar.plus

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.*
import java.util.Locale

class MainActivity : Activity() {
    data class Track(val uri: Uri, val name: String, val fmt: String, val size: Long, val title: String, val artist: String, val durMs: Long)
    private lateinit var player: MediaPlayer
    private val tracks = ArrayList<Track>()
    private var idx = -1
    private var prepared = false
    private var dark = true
    private val accent = 0xFF2F8CFF.toInt()
    private lateinit var nowTitle: TextView; private lateinit var nowSub: TextView; private lateinit var seek: SeekBar; private lateinit var timeTv: TextView; private lateinit var list: LinearLayout; private lateinit var status: TextView
    private val handler = Handler(Looper.getMainLooper()); private val tick = object : Runnable { override fun run() { updateProgress(); handler.postDelayed(this, 500) } }
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 18) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }
    private fun mmss(ms: Long) = String.format(Locale.US, "%d:%02d", ms / 60000, (ms / 1000) % 60)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        player = MediaPlayer()
        player.setOnCompletionListener { play((idx + 1) % tracks.size.coerceAtLeast(1)) }
        player.setOnPreparedListener { prepared = true; player.start(); updateProgress(); status.text = "▶ 正在播放：${tracks.getOrNull(idx)?.title ?: ""}" }
        player.setOnErrorListener { _, what, extra -> status.text = "播放错误（$what/$extra）"; prepared = false; true }
        val bgc = 0xFF121727.toInt(); val panel = 0xFF1B233A.toInt(); val fg = 0xFFF0F4FC.toInt(); val sub = 0xFFA0AECC.toInt()
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bgc); setPadding(dp(16), dp(16), dp(16), dp(12)) }
        root.addView(txt("foobar2000 Plus", 23f, fg, true)); root.addView(txt("Android 原生播放器 · 播放列表 / 进度 / 标签读取", 11f, sub).apply { setPadding(0, dp(2), 0, dp(12)) })

        val playerCard = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(0xFF1D3A66.toInt(), 22) }
        nowTitle = txt("未播放", 17f, fg, true); playerCard.addView(nowTitle)
        nowSub = txt("选择音频文件加入播放列表", 12f, sub).apply { setPadding(0, dp(3), 0, dp(10)) }; playerCard.addView(nowSub)
        seek = SeekBar(this).apply { max = 1000; setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) { if (fromUser && prepared) { try { player.seekTo((player.duration * p / 1000L).toInt()) } catch (_: Throwable) {} } }; override fun onStartTrackingTouch(sb: SeekBar?) {}; override fun onStopTrackingTouch(sb: SeekBar?) {} }) }
        playerCard.addView(seek, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        timeTv = txt("0:00 / 0:00", 11f, sub); playerCard.addView(timeTv)
        val ctrl = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        fun btn(s: String, w: Float, act: () -> Unit) = txt(s, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(9), dp(8), dp(9)); background = round(0xFF2F8CFF.toInt(), 14); setOnClickListener { act() } }
        val add = btn("＋ 添加音频", 0f) { pickFiles() }; val prev = btn("⏮", 0f) { play(idx - 1) }; val pp = btn("▶ / ⏸", 0f) { toggle() }; val next = btn("⏭", 0f) { play(idx + 1) }; val stop = btn("⏹", 0f) { stopPlay() }
        for ((i, b) in listOf(add, prev, pp, next, stop).withIndex()) { val lp = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, if (i == 0) 1.6f else 1f); if (i > 0) lp.setMargins(dp(6), 0, 0, 0); ctrl.addView(b, lp) }
        playerCard.addView(ctrl, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        root.addView(playerCard)

        status = txt("就绪。支持系统原生 MediaPlayer 可解码的 MP3/FLAC/WAV/OGG/Opus/AAC/M4A 等。", 11f, sub).apply { setPadding(0, dp(10), 0, dp(6)) }; root.addView(status)
        val listCard = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), dp(10), dp(12), dp(10)); background = round(panel, 20) }
        listCard.addView(txt("播放列表", 14f, fg, true).apply { setPadding(dp(4), 0, 0, dp(6)) })
        list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; listCard.addView(list)
        root.addView(ScrollView(this).apply { addView(listCard); setBackgroundColor(Color.TRANSPARENT) }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root); rebuildList(); handler.post(tick)
    }
    private fun pickFiles() {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "audio/*"; putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true) }
        @Suppress("DEPRECATION") startActivityForResult(i, 4001)
    }
    @Deprecated("Deprecated in Java") override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data); if (requestCode != 4001 || resultCode != Activity.RESULT_OK) return
        val uris = ArrayList<Uri>(); val c = data?.clipData
        if (c != null) for (i in 0 until c.itemCount) uris.add(c.getItemAt(i).uri) else data?.data?.let { uris.add(it) }
        for (u in uris) {
            try {
                val name = queryName(u); val fmt = name.substringAfterLast('.', "?").uppercase()
                val mmr = MediaMetadataRetriever(); mmr.setDataSource(this, u)
                val dur = mmr.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
                val title = mmr.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE) ?: name.substringBeforeLast('.')
                val artist = mmr.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST) ?: "未知艺术家"
                mmr.release()
                tracks.add(Track(u, name, fmt, 0, title, artist, dur))
            } catch (e: Throwable) { status.text = "读取失败：${e.message}" }
        }
        rebuildList(); if (idx < 0 && tracks.isNotEmpty()) play(0)
    }
    private fun queryName(uri: Uri): String { var n = "audio"; contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) n = c.getString(i) ?: n } }; return n }
    private fun rebuildList() {
        list.removeAllViews()
        if (tracks.isEmpty()) { list.addView(txt("尚未添加音频。点击“添加音频”可一次选择多个文件。", 12f, 0xFFA0AECC.toInt()).apply { setPadding(dp(6), dp(14), dp(6), dp(14)) }); return }
        for ((i, t) in tracks.withIndex()) {
            val row = txt((if (i == idx) "▶ " else "♪ ") + t.title + "  ·  " + t.artist + "  ·  " + t.fmt + "  " + mmss(t.durMs), 12.5f, if (i == idx) accent else 0xFFE6ECF8.toInt(), i == idx).apply { setPadding(dp(8), dp(11), dp(8), dp(11)); background = round(if (i == idx) 0xFF223E6C.toInt() else 0x00000000, 12); setOnClickListener { play(i) } }
            list.addView(row)
        }
    }
    private fun play(i: Int) {
        if (tracks.isEmpty()) return
        val n = tracks.size; idx = ((i % n) + n) % n; val t = tracks[idx]; prepared = false
        try { player.reset(); player.setDataSource(this, t.uri); player.prepareAsync(); nowTitle.text = t.title; nowSub.text = "${t.artist} · ${t.fmt}"; seek.progress = 0; rebuildList() } catch (e: Throwable) { status.text = "无法播放：${e.message}" }
    }
    private fun toggle() { if (!prepared) { if (tracks.isNotEmpty()) play(if (idx < 0) 0 else idx); return }; try { if (player.isPlaying) { player.pause(); status.text = "⏸ 已暂停" } else { player.start(); status.text = "▶ 正在播放" } } catch (_: Throwable) {}; updateProgress() }
    private fun stopPlay() { try { if (prepared) { player.pause(); player.seekTo(0); seek.progress = 0; updateProgress(); status.text = "⏹ 已停止" } } catch (_: Throwable) {} }
    private fun updateProgress() {
        if (!prepared) { timeTv.text = "0:00 / 0:00"; return }
        try { val pos = player.currentPosition.toLong(); val dur = player.duration.toLong().coerceAtLeast(1); seek.progress = (pos * 1000 / dur).toInt(); timeTv.text = mmss(pos) + " / " + mmss(dur) } catch (_: Throwable) {}
    }
    override fun onDestroy() { handler.removeCallbacks(tick); try { player.release() } catch (_: Throwable) {}; super.onDestroy() }
}
