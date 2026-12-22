package app.jithub.android

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.Typeface
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import java.io.File

/** 极简 ContentProvider：把下载目录里的文件以 content:// 形式共享给安装器/查看器 */
class JithubProvider : ContentProvider() {
    override fun onCreate(): Boolean = true
    override fun getType(uri: Uri): String = "*/*"
    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val ctx = context!!
        val name = uri.lastPathSegment ?: throw java.io.FileNotFoundException("bad uri")
        val candidates = listOf(
            File(Store(ctx).downloadDir, name),
            File(Store(ctx).defaultDownloadDir(), name),
        )
        for (f in candidates) {
            if (f.exists()) return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
        }
        throw java.io.FileNotFoundException(name)
    }
    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?): Int = 0
}

class Widgets(private val ctx: Context, private val pal: Palette) {

    fun toast(msg: String) = Toast.makeText(ctx, msg, Toast.LENGTH_SHORT).show()

    fun iconView(name: String, color: Int, sizeDp: Float = 22f) = IconView(ctx, name, color, sizeDp)

    /** 应用图标 46dp：本地 PNG 或首字母色块 */
    fun appIcon(fullName: String, title: String, sizeDp: Int = 46): View {
        val px = ctx.dp(sizeDp)
        val bmp: Bitmap? = Net.assetIcon(ctx, fullName)
        val holder = FrameLayout(ctx)
        holder.layoutParams = LinearLayout.LayoutParams(px, px)
        if (bmp != null) {
            val iv = ImageView(ctx)
            iv.layoutParams = FrameLayout.LayoutParams(px, px)
            iv.scaleType = ImageView.ScaleType.FIT_CENTER
            iv.setImageBitmap(bmp)
            holder.addView(iv)
        } else {
            val palette = intArrayOf(0xFF2F6BFF.toInt(), 0xFF7C3AED.toInt(), 0xFF0EA5E9.toInt(), 0xFF10B981.toInt(), 0xFFF59E0B.toInt(), 0xFFEF4444.toInt(), 0xFFEC4899.toInt())
            val seed = fullName.fold(7) { a, c -> a * 31 + c.code }
            val bg = palette[Math.floorMod(seed, palette.size)]
            val tv = TextView(ctx)
            tv.layoutParams = FrameLayout.LayoutParams(px, px)
            tv.gravity = Gravity.CENTER
            tv.text = (title.firstOrNull() ?: '?').uppercase()
            tv.setTextColor(0xFFFFFFFF.toInt())
            tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeDp * 0.42f)
            tv.typeface = Typeface.DEFAULT_BOLD
            tv.background = Ui.rounded(ctx, bg, sizeDp * 0.22f)
            holder.addView(tv)
        }
        return holder
    }

    /** 应用卡片（3 列网格里的一个格子 → 这里做成整行卡片，手机上更易读） */
    fun appCard(app: AppInfo, onClick: () -> Unit): View {
        val card = Ui.hbox(ctx)
        card.setPadding(ctx.dp(12), ctx.dp(10), ctx.dp(12), ctx.dp(10))
        card.background = Ui.rounded(ctx, pal.card, 14f, pal.border, 1f)
        card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = ctx.dp(8) }
        card.addView(appIcon(app.fullName, app.title, 46))
        card.addView(Ui.hspace(ctx, 12))
        val col = Ui.vbox(ctx)
        col.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        col.addView(Ui.label(ctx, app.title, 15.5f, pal.text, true))
        val sub = TextView(ctx)
        sub.text = "${Repo.catLabel(Repo.primaryGroup(app))} · ★ ${Repo.hot(app.stars)}"
        sub.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
        sub.setTextColor(pal.muted)
        sub.ellipsize = android.text.TextUtils.TruncateAt.END
        sub.maxLines = 1
        col.addView(sub)
        card.addView(col)
        card.addView(Ui.hspace(ctx, 8))
        val get = Ui.button(ctx, if (app.dl("android") != null) "获取" else "查看", 12.5f, pal.accent, pal.accentSoft, 9f, 12, 7)
        card.addView(get)
        card.setOnClickListener { onClick() }
        return card
    }

    fun rankRow(app: AppInfo, rank: Int?, rightText: String, note: String, onClick: () -> Unit): View {
        val row = Ui.hbox(ctx)
        row.setPadding(ctx.dp(10), ctx.dp(9), ctx.dp(10), ctx.dp(9))
        row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = ctx.dp(2) }
        row.background = Ui.rounded(ctx, pal.card, 12f)
        if (rank != null) {
            val num = Ui.label(ctx, "${rank + 1}", 14f, if (rank <= 2) pal.accent else pal.muted, true)
            num.layoutParams = LinearLayout.LayoutParams(ctx.dp(26), ViewGroup.LayoutParams.WRAP_CONTENT)
            num.gravity = Gravity.CENTER
            row.addView(num)
        }
        row.addView(appIcon(app.fullName, app.title, 40))
        row.addView(Ui.hspace(ctx, 10))
        val col = Ui.vbox(ctx)
        col.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        col.addView(Ui.label(ctx, app.title, 14.5f, pal.text, true))
        val sub = TextView(ctx)
        sub.text = if (note.isEmpty()) app.summary else "${app.summary} · $note"
        sub.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
        sub.setTextColor(pal.muted)
        sub.maxLines = 1
        sub.ellipsize = android.text.TextUtils.TruncateAt.END
        col.addView(sub)
        row.addView(col)
        row.addView(Ui.hspace(ctx, 8))
        val rt = Ui.label(ctx, rightText, 12f, pal.muted)
        row.addView(rt)
        row.setOnClickListener { onClick() }
        return row
    }

    fun sectionTitle(title: String, count: String? = null, action: String? = null, onAction: (() -> Unit)? = null): View {
        val row = Ui.hbox(ctx)
        row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = ctx.dp(10); bottomMargin = ctx.dp(8)
        }
        row.addView(Ui.label(ctx, title, 20f, pal.text, true))
        if (count != null) {
            row.addView(Ui.hspace(ctx, 8))
            row.addView(Ui.label(ctx, count, 12.5f, pal.muted))
        }
        row.addView(View(ctx).apply { layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
        if (action != null && onAction != null) {
            val a = Ui.label(ctx, "$action ›", 13.5f, pal.accent)
            a.setOnClickListener { onAction() }
            row.addView(a)
        }
        return row
    }

    fun pageHeader(title: String, subtitle: String? = null, actionText: String? = null, onAction: (() -> Unit)? = null): View {
        val row = Ui.hbox(ctx)
        row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = ctx.dp(10) }
        val col = Ui.vbox(ctx)
        col.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        col.addView(Ui.label(ctx, title, 24f, pal.text, true))
        if (subtitle != null) {
            val s = Ui.label(ctx, subtitle, 12.5f, pal.muted)
            s.setPadding(0, ctx.dp(2), 0, 0)
            col.addView(s)
        }
        row.addView(col)
        if (actionText != null && onAction != null) {
            val b = Ui.button(ctx, actionText, 13f, pal.accent, pal.accentSoft, 18f, 14, 7)
            b.setOnClickListener { onAction() }
            row.addView(b)
        }
        return row
    }

    fun backHeader(title: String, onBack: () -> Unit, actionView: View? = null): View {
        val row = Ui.hbox(ctx)
        row.setPadding(ctx.dp(14), ctx.dp(10), ctx.dp(14), ctx.dp(8))
        row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        val back = iconView("back", pal.text, 22f)
        val bl = FrameLayout(ctx)
        bl.layoutParams = LinearLayout.LayoutParams(ctx.dp(38), ctx.dp(38))
        bl.addView(back)
        (back.layoutParams as LinearLayout.LayoutParams).gravity = Gravity.CENTER
        bl.setOnClickListener { onBack() }
        row.addView(bl)
        row.addView(Ui.label(ctx, title, 16f, pal.text2))
        row.addView(View(ctx).apply { layoutParams = LinearLayout.LayoutParams(0, 1, 1f) })
        if (actionView != null) row.addView(actionView)
        return row
    }

    fun searchBox(hint: String, initial: String = "", onText: ((String) -> Unit)? = null): android.widget.EditText {
        val et = android.widget.EditText(ctx)
        et.hint = hint
        et.setText(initial)
        et.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
        et.setTextColor(pal.text)
        et.setHintTextColor(pal.muted)
        et.background = Ui.rounded(ctx, pal.card, 12f, pal.border, 1f)
        et.setPadding(ctx.dp(14), ctx.dp(10), ctx.dp(14), ctx.dp(10))
        et.isSingleLine = true
        et.inputType = android.text.InputType.TYPE_CLASS_TEXT
        et.setOnEditorActionListener { _, _, _ -> onText?.invoke(et.text.toString()); true }
        return et
    }
}