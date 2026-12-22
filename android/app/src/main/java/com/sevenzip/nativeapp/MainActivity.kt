package com.sevenzip.nativeapp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.*
import java.io.File
import java.util.zip.ZipFile

class MainActivity : Activity() {
    private val bg = ArrayList<View>()
    private val cards = ArrayList<View>()
    private lateinit var list: LinearLayout
    private lateinit var status: TextView
    private var dark = false
    private var accent = 0xFF0A66FF.toInt()
    private var currentZip: File? = null

    private fun font(): Typeface = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold(): Typeface = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun round(color: Int, r: Int = 22): GradientDrawable = GradientDrawable().apply { setColor(color); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, size: Float, color: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = size; setTextColor(color); typeface = if (b) bold() else font() }
    private fun refreshTheme() {
        val prefs = getSharedPreferences("sevenzip_native", MODE_PRIVATE)
        dark = prefs.getBoolean("dark", false); accent = prefs.getInt("accent", 0xFF0A66FF.toInt())
        val bgc = if (dark) 0xFF101318.toInt() else 0xFFF3F5F9.toInt()
        val card = if (dark) 0xFF1B2029.toInt() else Color.WHITE
        val fg = if (dark) 0xFFE8ECF4.toInt() else 0xFF172033.toInt()
        val sub = if (dark) 0xFF9AA6BC.toInt() else 0xFF64718A.toInt()
        window.decorView.setBackgroundColor(bgc)
        for (v in bg) v.setBackgroundColor(bgc)
        for (v in cards) v.background = round(card)
        status.setTextColor(sub)
        if (::list.isInitialized) renderEntries()
    }
    private fun prefs() = getSharedPreferences("sevenzip_native", MODE_PRIVATE)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = prefs()
        val saved = prefs.getInt("accent", 0)
        if (saved == 0) { try { accent = getColor(android.R.color.system_accent1_600) } catch (_: Throwable) { accent = 0xFF0A66FF.toInt() }; prefs.edit().putInt("accent", accent).apply() } else accent = saved
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(18), dp(18), dp(12)); gravity = Gravity.TOP }
        val header = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val title = txt("7-Zip 文件管理器", 22f, 0xFF172033.toInt(), true)
        header.addView(title, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        val darkBtn = txt("深色", 13f, 0xFF172033.toInt(), true).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { prefs().edit().putBoolean("dark", !dark).apply(); refreshTheme() } }
        bg.add(darkBtn); header.addView(darkBtn); root.addView(header)
        val sub = txt("纯原生 Rust/Android 引擎 · 本机 ZIP 浏览与解压", 12f, 0xFF64718A.toInt()).apply { setPadding(0, dp(2), 0, dp(14)) }
        status = sub; root.addView(sub)

        val card1 = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(16), dp(16), dp(16)) }
        cards.add(card1)
        val pick = txt("选择 ZIP 压缩包", 14f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(10), dp(12), dp(10)); setOnClickListener { pickZip() }; background = round(accent, 16) }
        card1.addView(pick, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        val extract = txt("解压到应用目录", 14f, 0xFF172033.toInt(), true).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(10), dp(12), dp(10)); setOnClickListener { extractAll() }; background = round(0x140A66FF, 16) }
        bg.add(extract)
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(8)
        card1.addView(extract, lp)
        val info = txt("支持 ZIP（含 APK/JAR/DOCX 等 ZIP 容器）浏览与解压。7z/RAR/TAR/ISO 等格式请使用 Ubuntu / Windows 桌面端内置官方 7zz 引擎。", 12f, 0xFF64718A.toInt()).apply { setPadding(0, dp(10), 0, 0); setLineSpacing(0f, 1.2f) }
        card1.addView(info); root.addView(card1)

        val card2 = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(12), dp(14), dp(12)) }
        cards.add(card2)
        list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val sv = ScrollView(this).apply { addView(list) }
        card2.addView(sv, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(380)))
        val lp2 = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp2.topMargin = dp(12)
        root.addView(card2, lp2)
        setContentView(ScrollView(this).apply { addView(root); setBackgroundColor(0xFFF3F5F9.toInt()) })
        refreshTheme(); headerCardsFix(card1, card2); refreshTheme(); darkBtn.background = round(accent, 20); darkBtn.setTextColor(Color.WHITE); extract.background = round(0x220A66FF, 16); extract.setTextColor(accent)
    }
    private fun headerCardsFix(vararg v: View) { /* cards already registered */ }
    private fun pickZip() {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "*/*" }
        @Suppress("DEPRECATION") startActivityForResult(i, 1001)
    }
    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == 1001 && resultCode == Activity.RESULT_OK) {
            data?.data?.let { uri -> copyAndOpen(uri) }
        }
    }
    private fun nameOf(uri: Uri): String { var n = "archive.zip"; contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) n = c.getString(i) ?: n } }; return n }
    private fun copyAndOpen(uri: Uri) {
        try {
            val f = File(cacheDir, "open_" + nameOf(uri).replace('/', '_'))
            contentResolver.openInputStream(uri)?.use { ins -> f.outputStream().use { ins.copyTo(it) } }
            currentZip = f
            val zf = ZipFile(f); val cnt = zf.size(); zf.close()
            status.text = "已打开：${f.name} · $cnt 个条目"
            renderEntries()
        } catch (e: Throwable) { status.text = "无法读取该文件：${e.message}"; list.removeAllViews() }
    }
    private fun renderEntries() {
        if (!::list.isInitialized) return
        list.removeAllViews()
        val fg = if (dark) 0xFFE8ECF4.toInt() else 0xFF172033.toInt(); val sub = if (dark) 0xFF9AA6BC.toInt() else 0xFF64718A.toInt()
        val zip = currentZip
        if (zip == null) { list.addView(txt("尚未选择压缩包。点击上方按钮选择 ZIP 文件后在此查看条目。", 13f, sub).apply { setPadding(dp(4), dp(14), dp(4), dp(14)) }); return }
        try {
            ZipFile(zip).use { zf ->
                val entries = zf.entries().toList().take(400)
                for (e in entries) {
                    val row = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(6), dp(8), dp(6), dp(8)) }
                    row.addView(txt((if (e.isDirectory) "📁 " else "📄 ") + e.name, 13f, fg, !e.isDirectory).apply { maxLines = 1 })
                    val meta = if (e.isDirectory) "文件夹" else "${e.size} B" + (if (e.lastModifiedTime != null) " · " + e.lastModifiedTime.toString().take(16) else "")
                    row.addView(txt(meta, 11f, sub))
                    list.addView(row)
                    list.addView(View(this).apply { setBackgroundColor(if (dark) 0xFF2A3240.toInt() else 0xFFE9EDF5.toInt()); layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 1) })
                }
            }
        } catch (e: Throwable) { list.addView(txt("读取失败：${e.message}", 13f, sub)) }
    }
    private fun extractAll() {
        val zip = currentZip ?: run { status.text = "请先选择 ZIP 压缩包"; return }
        val dest = File(getExternalFilesDir(null), "extracted/" + zip.nameWithoutExtension)
        try {
            dest.mkdirs(); var n = 0; var bytes = 0L
            ZipFile(zip).use { zf ->
                for (e in zf.entries()) {
                    val out = File(dest, e.name); if (!out.canonicalPath.startsWith(dest.canonicalPath)) continue
                    if (e.isDirectory) out.mkdirs() else { out.parentFile?.mkdirs(); zf.getInputStream(e).use { ins -> out.outputStream().use { ins.copyTo(it) } }; bytes += out.length(); n++ }
                }
            }
            status.text = "已解压 $n 个文件（${bytes} B）到：${dest.absolutePath}"
        } catch (e: Throwable) { status.text = "解压失败：${e.message}" }
    }
}
