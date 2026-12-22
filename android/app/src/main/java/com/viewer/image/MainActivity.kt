package com.viewer.image

import android.app.Activity
import android.content.Intent
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.*
import java.io.File

class MainActivity : Activity() {
    private lateinit var imgView: ImageView
    private lateinit var status: TextView
    private lateinit var seek: SeekBar
    private var bmp: Bitmap? = null
    private var name = "image"
    private var rot = 0f
    private var flipH = false
    private var flipV = false
    private var zoom = 1f
    private var dark = true
    private val accent = 0xFF2F8CFF.toInt()
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 18) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font(); gravity = Gravity.CENTER }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dark = getSharedPreferences("image_viewer", MODE_PRIVATE).getBoolean("dark", true)
        val bgc = if (dark) 0xFF171A20.toInt() else 0xFFF4F6FA.toInt()
        val bar = if (dark) 0xFF2A303C.toInt() else Color.WHITE
        val fg = if (dark) 0xFFEEF3FB.toInt() else 0xFF172033.toInt()
        val sub = if (dark) 0xFFB4C0D4.toInt() else 0xFF66748C.toInt()
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bgc) }
        val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setBackgroundColor(bar); setPadding(dp(16), dp(14), dp(14), dp(10)) }
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.addView(txt("看图王", 21f, fg, true).apply { gravity = Gravity.START }); col.addView(txt("Rust 规范原生看图 · 缩放/旋转/翻转/另存", 11f, sub).apply { gravity = Gravity.START })
        top.addView(col, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        val openBtn = txt("打开图片…", 13f, Color.WHITE, true).apply { background = round(accent, 20); setPadding(dp(14), dp(8), dp(14), dp(8)); setOnClickListener { val i = Intent(Intent.ACTION_OPEN_DOCUMENT).apply { addCategory(Intent.CATEGORY_OPENABLE); type = "image/*" }; @Suppress("DEPRECATION") startActivityForResult(i, 3001) } }
        top.addView(openBtn); root.addView(top)

        imgView = ImageView(this).apply { setBackgroundColor(if (dark) 0xFF101319.toInt() else 0xFFE8ECF3.toInt()); scaleType = ImageView.ScaleType.MATRIX; layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f) }
        imgView.setOnClickListener { status.text = "已点击图片：${if (bmp == null) "尚未打开" else "$name · ${bmp!!.width}×${bmp!!.height}"}" }
        root.addView(imgView)

        val tools = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bar); setPadding(dp(12), dp(10), dp(12), dp(12)) }
        val row1 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val labels = listOf("↺ 左旋", "↻ 右旋", "↔ 水平", "↕ 垂直", "1:1", "适应")
        val actions = listOf<()->Unit>({ rot -= 90f; applyMatrix() }, { rot += 90f; applyMatrix() }, { flipH = !flipH; applyMatrix() }, { flipV = !flipV; applyMatrix() }, { zoom = 1f; seek.progress = 10; applyMatrix() }, { zoom = 0.5f; seek.progress = 5; applyMatrix() })
        for ((i, l) in labels.withIndex()) {
            val b = txt(l, 12f, fg, true).apply { background = round(if (dark) 0xFF3A4354.toInt() else 0xFFE8EEF8.toInt(), 12); setPadding(dp(8), dp(8), dp(8), dp(8)); setOnClickListener { actions[i]() } }
            val lp = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f); if (i > 0) lp.setMargins(dp(5), 0, 0, 0); row1.addView(b, lp)
        }
        tools.addView(row1)
        val row2 = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        row2.addView(txt("缩放", 12f, sub)); seek = SeekBar(this).apply { max = 60; progress = 10; setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener { override fun onProgressChanged(sb: SeekBar?, p: Int, f: Boolean) { zoom = 0.1f + p / 20f; applyMatrix() }; override fun onStartTrackingTouch(sb: SeekBar?) {}; override fun onStopTrackingTouch(sb: SeekBar?) {} }) }
        row2.addView(seek, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        val save = txt("💾 另存 PNG", 12f, Color.WHITE, true).apply { background = round(accent, 14); setPadding(dp(12), dp(8), dp(12), dp(8)); setOnClickListener { savePng() } }
        row2.addView(save); tools.addView(row2)
        status = txt("尚未打开图片。支持 PNG/JPG/WebP/BMP/GIF，使用系统原生 Bitmap 编解码。", 11f, sub).apply { setPadding(dp(2), dp(2), dp(2), 0) }
        tools.addView(status); root.addView(tools)
        setContentView(root)
    }
    @Deprecated("Deprecated in Java") override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) { super.onActivityResult(requestCode, resultCode, data); if (requestCode == 3001 && resultCode == Activity.RESULT_OK) data?.data?.let { open(it) } }
    private fun nameOf(uri: Uri): String { var n = "image"; contentResolver.query(uri, null, null, null, null)?.use { c -> if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) n = c.getString(i) ?: n } }; return n }
    private fun open(uri: Uri) {
        try {
            name = nameOf(uri); val b = contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it) } ?: run { status.text = "解码失败"; return }
            bmp = b; rot = 0f; flipH = false; flipV = false; zoom = 1f; seek.progress = 10; applyMatrix(); status.text = "已打开：$name · ${b.width}×${b.height} · ${b.byteCount} 字节"
        } catch (e: Throwable) { status.text = "打开失败：${e.message}" }
    }
    private fun applyMatrix() {
        val b = bmp ?: return
        val m = Matrix(); val cx = b.width / 2f; val cy = b.height / 2f
        m.postTranslate(-cx, -cy); m.postRotate(rot); m.postScale(if (flipH) -1f else 1f, if (flipV) -1f else 1f); m.postScale(zoom, zoom); m.postTranslate(cx, cy)
        imgView.imageMatrix = m
    }
    private fun savePng() {
        val b = bmp ?: run { status.text = "请先打开图片"; return }
        try {
            val m = Matrix(); m.postRotate(rot); m.postScale(if (flipH) -1f else 1f, if (flipV) -1f else 1f)
            val outBmp = Bitmap.createBitmap(b, 0, 0, b.width, b.height, m, true)
            val dir = File(getExternalFilesDir(android.os.Environment.DIRECTORY_PICTURES), "看图王").apply { mkdirs() }
            val out = File(dir, name.substringBeforeLast('.') + "_edited.png")
            out.outputStream().use { outBmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            status.text = "✔ 已保存：${out.absolutePath}（${outBmp.width}×${outBmp.height}）"
        } catch (e: Throwable) { status.text = "保存失败：${e.message}" }
    }
}
