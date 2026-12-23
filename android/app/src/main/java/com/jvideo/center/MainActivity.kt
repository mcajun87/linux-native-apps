package com.jvideo.center

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.Gravity
import android.view.View
import android.widget.*
import java.util.Locale

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private var tab = 0
    private val pink = 0xFFFB7299.toInt(); private val blue = 0xFF58A6FF.toInt()
    private val modes = listOf(Triple("B 站","https://www.bilibili.com","番剧 / 国创 / 纪录片 / 电影 / 电视剧 / 综艺 / 热门 / 排行"), Triple("网易云音乐","https://music.163.com","官方榜单 / 歌单 / 搜索 / 歌词"), Triple("抖音","https://www.douyin.com","推荐流 / 搜索 / 本地片库"), Triple("红果短剧","https://hongguo.com","热播榜 / 真人剧 / 漫剧 / AI 剧 / 选集"), Triple("番茄小说","https://fanqienovel.com","推荐 / 分类 / 本地 TXT 阅读"), Triple("微信读书","https://weread.qq.com","书架 / 阅读"))
    private var media = ArrayList<Pair<String,String>>()
    private var status = "尚未扫描本地媒体"
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_AUDIO), 7) else if (Build.VERSION.SDK_INT >= 23) requestPermissions(arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE), 7)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF0D1117.toInt()); setPadding(dp(14), dp(18), dp(14), dp(10)) }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(txt("J", 17f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(pink, 12); setPadding(dp(10), dp(6), dp(10), dp(6)) })
        head.addView(txt(" Jvideo 影音中心", 20f, 0xFFE6EDF3.toInt(), true), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(txt("刷新", 12f, pink, true).apply { background = round(0xFF21262D.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(head); root.addView(txt("v0.13.0 · Android 原生版 · 六模式影音中心", 11f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(4), 0, dp(10)) })
        root.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(10)) }.also { row -> for ((i, t) in listOf("影音", "本地媒体", "关于").withIndex()) { val c = txt(t, 12f, if (i == tab) Color.WHITE else 0xFF4C5A73.toInt(), i == tab).apply { background = round(if (i == tab) pink else 0xFF21262D.toInt(), 16); setPadding(dp(13), dp(8), dp(13), dp(8)); setOnClickListener { tab = i; build() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT); if (i > 0) lp.setMargins(dp(7), 0, 0, 0); row.addView(c, lp) } }) })
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) }); setContentView(root); build()
    }
    private fun card(title: String, body: String, btn: String? = null, act: (() -> Unit)? = null) {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(0xFF161B22.toInt(), 20).apply { setStroke(dp(1), 0xFF30363D.toInt()) } }
        c.addView(txt(title, 15f, 0xFFE6EDF3.toInt(), true)); c.addView(txt(body, 12.5f, 0xFF8B949E.toInt()).apply { setPadding(0, dp(7), 0, 0); setLineSpacing(0f, 1.2f) })
        if (btn != null && act != null) c.addView(txt(btn, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(pink, 14); setOnClickListener { act() } }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        content.addView(c, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
    }
    private fun scanLocal() {
        media.clear(); var vc = 0; var ac = 0
        try { val proj = arrayOf(MediaStore.Video.Media.DISPLAY_NAME, MediaStore.Video.Media.DATE_MODIFIED, MediaStore.Video.Media.SIZE); val c = contentResolver.query(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, proj, null, null, MediaStore.Video.Media.DATE_MODIFIED + " DESC"); c?.use { while (it.moveToNext() && media.size < 200) { val name = it.getString(0) ?: "视频"; val size = it.getLong(2); media.add(name to String.format(Locale.US, "视频 · %.1f MB", size / 1048576.0)); vc++ } } } catch (_: Throwable) {}
        try { val proj = arrayOf(MediaStore.Audio.Media.DISPLAY_NAME, MediaStore.Audio.Media.SIZE); val c = contentResolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, proj, null, null, MediaStore.Audio.Media.DATE_MODIFIED + " DESC"); c?.use { while (it.moveToNext() && media.size < 400) { val name = it.getString(0) ?: "音乐"; media.add(name to "音乐"); ac++ } } } catch (_: Throwable) {}
        status = "本地媒体库：视频 $vc 个，音乐 $ac 个（受分区存储权限影响，仅列出可访问文件）"
    }
    private fun build() {
        content.removeAllViews()
        if (tab == 0) {
            card("六模式影音中心", "选择模式后使用系统默认浏览器打开该平台（纯原生界面，不内嵌 WebView）。"); for ((n, _, d) in modes) card(n, d, "打开 $n") { try { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(modes.first { it.first == n }.second))) } catch (_: Throwable) {} }
        } else if (tab == 1) {
            scanLocal(); card("本地媒体库", status, "重新扫描") { build() }; for ((n, d) in media.take(100)) card(n, d); if (media.isEmpty()) card("暂无媒体", "未找到可访问的视频/音乐，或未授予媒体读取权限。")
        } else {
            card("Jvideo 影音中心 0.13.0 · Android 原生版", "设备：${Build.MANUFACTURER} ${Build.MODEL} · Android ${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\n\n纯原生 Android View（无 WebView/网页壳）：六模式导航、本地视频/音乐媒体库扫描与系统播放器打开。\n\n精简说明：Android 端不包含 Ubuntu 版的 B站/网易云匿名接口解析、抖音 a_bogus 签名、红果选集解析与下载管线，在线内容通过系统浏览器打开。")
        }
    }
}
