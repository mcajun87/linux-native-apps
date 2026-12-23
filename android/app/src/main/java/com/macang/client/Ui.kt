package com.macang.client

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Build
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

class Palette(
    val dark: Boolean,
    val bg: Int, val sidebar: Int, val card: Int, val card2: Int, val border: Int,
    val text: Int, val text2: Int, val muted: Int, val accent: Int, val accentSoft: Int,
    val red: Int, val green: Int, val warn: Int,
)

fun dynamicSeed(ctx: Context): Int? {
    if (Build.VERSION.SDK_INT < 31) return null
    return try {
        ctx.resources.getColor(android.R.color.system_accent1_500, ctx.theme)
    } catch (_: Throwable) { null }
}

fun palette(dark: Boolean, dynamic: Int? = null): Palette {
    // 澎湃 4 / ColorOS 17 / One UI 9.5 风格：低饱和底色、纯白/深灰分组卡片、柔和描边、紫色强调色
    if (dark) {
        val bg = dynamic?.let { mix(it, 0xFF0E0E12.toInt(), 0.93f) } ?: 0xFF0F0F13.toInt()
        val card = dynamic?.let { mix(it, 0xFF141418.toInt(), 0.88f) } ?: 0xFF1A1A20.toInt()
        val acc = dynamic?.let { mix(it, 0xFFFFFFFF.toInt(), 0.25f) } ?: 0xFFB39CFF.toInt()
        return Palette(
            dark = true, bg = bg, sidebar = mix(bg, 0xFF000000.toInt(), 0.10f),
            card = card, card2 = mix(card, 0xFFFFFFFF.toInt(), 0.07f),
            border = mix(card, 0xFFFFFFFF.toInt(), 0.11f), text = 0xFFF2F0F7.toInt(), text2 = 0xFFC8C5D2.toInt(), muted = 0xFF9894A3.toInt(),
            accent = acc, accentSoft = dynamic?.let { mix(it, 0xFF2A2340.toInt(), 0.30f) } ?: 0xFF342C55.toInt(),
            red = 0xFFFF8A80.toInt(), green = 0xFF7DDC9A.toInt(), warn = 0xFFFFC46B.toInt(),
        )
    } else {
        val bg = dynamic?.let { mix(it, 0xFFF6F6FA.toInt(), 0.95f) } ?: 0xFFF5F5F9.toInt()
        val card = dynamic?.let { mix(it, 0xFFFFFFFF.toInt(), 0.985f) } ?: 0xFFFFFFFF.toInt()
        val acc = dynamic?.let { mix(it, 0xFF000000.toInt(), 0.34f) } ?: 0xFF6848D8.toInt()
        return Palette(
            dark = false, bg = bg, sidebar = mix(bg, 0xFF000000.toInt(), 0.02f),
            card = card, card2 = mix(bg, acc, 0.06f),
            border = mix(bg, 0xFF1A1720.toInt(), 0.08f), text = 0xFF17161B.toInt(), text2 = 0xFF48464F.toInt(), muted = 0xFF7D7A88.toInt(),
            accent = acc, accentSoft = dynamic?.let { mix(it, 0xFFFFFFFF.toInt(), 0.82f) } ?: 0xFFECE6FF.toInt(),
            red = 0xFFD93025.toInt(), green = 0xFF1B873F.toInt(), warn = 0xFFB26A00.toInt(),
        )
    }
}

private fun buildFallbackFont(ctx: Context, asset: String, weight: Int, fallback: Typeface): Typeface {
    if (Build.VERSION.SDK_INT < 29) return fallback
    return try {
        val cache = java.io.File(ctx.cacheDir, asset.replace('/', '_'))
        if (!cache.exists() || cache.length() == 0L) {
            ctx.assets.open(asset).use { inp -> cache.outputStream().use { out -> inp.copyTo(out) } }
        }
        val font = android.graphics.fonts.Font.Builder(cache).setWeight(weight).build()
        val fam = android.graphics.fonts.FontFamily.Builder(font).build()
        Typeface.CustomFallbackBuilder(fam).setSystemFallback("sans-serif").build()
    } catch (_: Throwable) { fallback }
}

object AppFonts {
    private var regular: Typeface? = null
    private var bold: Typeface? = null
    fun init(ctx: Context) {
        if (regular != null) return
        val reg = try { Typeface.createFromAsset(ctx.assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
        val bld = try { Typeface.createFromAsset(ctx.assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
        // 思源黑体负责中英文，emoji/符号回退到系统字体，避免商店描述里出现「☒」豆腐块
        regular = buildFallbackFont(ctx, "fonts/SourceHanSansCN-Regular.otf", 400, reg)
        bold = buildFallbackFont(ctx, "fonts/SourceHanSansCN-Bold.otf", 700, bld)
    }
    fun get(ctx: Context, isBold: Boolean): Typeface {
        init(ctx)
        return if (isBold) (bold ?: Typeface.DEFAULT_BOLD) else (regular ?: Typeface.DEFAULT)
    }
}

fun mix(c1: Int, c2: Int, t: Float): Int {
    val f = { a: Int, b: Int -> (a * (1 - t) + b * t + 0.5f).toInt().coerceIn(0, 255) }
    return Color.argb(255, f(Color.red(c1), Color.red(c2)), f(Color.green(c1), Color.green(c2)), f(Color.blue(c1), Color.blue(c2)))
}

fun alpha(c: Int, a: Int): Int = Color.argb(a, Color.red(c), Color.green(c), Color.blue(c))

fun Context.dp(v: Number): Int = (v.toFloat() * resources.displayMetrics.density + 0.5f).toInt()
fun Context.sp(v: Number): Float = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, v.toFloat(), resources.displayMetrics)

object Ui {
    fun rounded(ctx: Context, bg: Int, radiusDp: Float, borderColor: Int = 0, borderDp: Float = 0f): GradientDrawable {
        val g = GradientDrawable()
        g.shape = GradientDrawable.RECTANGLE
        g.setColor(bg)
        g.cornerRadius = ctx.dp(radiusDp).toFloat()
        if (borderColor != 0) g.setStroke(ctx.dp(borderDp.coerceAtLeast(1f)), borderColor)
        return g
    }

    fun label(ctx: Context, text: CharSequence, sizeSp: Float, color: Int, bold: Boolean = false): TextView {
        val t = TextView(ctx)
        t.text = text
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
        t.setTextColor(color)
        t.typeface = AppFonts.get(ctx, bold)
        t.setLineSpacing(0f, 1.18f)
        t.includeFontPadding = false
        return t
    }

    fun fills(t: TextView): TextView {
        t.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        return t
    }

    fun button(
        ctx: Context, text: CharSequence, sizeSp: Float, fg: Int, bg: Int, radiusDp: Float = 10f,
        padH: Int = 16, padV: Int = 9, bold: Boolean = true, border: Int = 0,
    ): TextView {
        val t = TextView(ctx)
        t.text = text
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, sizeSp)
        t.setTextColor(fg)
        t.typeface = AppFonts.get(ctx, bold)
        t.gravity = Gravity.CENTER
        t.includeFontPadding = false
        t.setPadding(ctx.dp(padH), ctx.dp(padV), ctx.dp(padH), ctx.dp(padV))
        // 统一为 ColorOS/One UI 风格的胶囊/大圆角按钮
        t.background = rounded(ctx, bg, radiusDp.coerceAtLeast(14f), border, 1f)
        t.isClickable = true
        t.isFocusable = true
        return t
    }

    fun pill(ctx: Context, text: CharSequence, fg: Int, bg: Int, sizeSp: Float = 11.5f): TextView {
        val t = label(ctx, text, sizeSp, fg)
        t.setPadding(ctx.dp(10), ctx.dp(4), ctx.dp(10), ctx.dp(5))
        t.background = rounded(ctx, bg, 100f)
        return t
    }

    fun vbox(ctx: Context, padH: Int = 0, padV: Int = 0): LinearLayout {
        val l = LinearLayout(ctx)
        l.orientation = LinearLayout.VERTICAL
        l.setPadding(ctx.dp(padH), ctx.dp(padV), ctx.dp(padH), ctx.dp(padV))
        return l
    }

    fun hbox(ctx: Context): LinearLayout {
        val l = LinearLayout(ctx)
        l.orientation = LinearLayout.HORIZONTAL
        l.gravity = Gravity.CENTER_VERTICAL
        return l
    }

    fun card(ctx: Context, pal: Palette, radiusDp: Float = 26f): LinearLayout {
        val l = vbox(ctx, 16, 14)
        l.background = rounded(ctx, pal.card, radiusDp, pal.border, 1f)
        l.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            bottomMargin = ctx.dp(10)
        }
        return l
    }

    fun lp(w: Int, h: Int, weight: Float = 0f): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(w, h).apply { this.weight = weight }

    fun margin(v: View, l: Int = 0, t: Int = 0, r: Int = 0, b: Int = 0) {
        val p = v.layoutParams
        if (p is ViewGroup.MarginLayoutParams) {
            p.setMargins(dpOf(v, l), dpOf(v, t), dpOf(v, r), dpOf(v, b))
            v.layoutParams = p
        }
    }

    private fun dpOf(v: View, d: Int): Int = (d * v.resources.displayMetrics.density + 0.5f).toInt()

    fun spacer(ctx: Context, h: Int): View {
        val v = View(ctx)
        v.layoutParams = LinearLayout.LayoutParams(1, ctx.dp(h))
        return v
    }

    fun divider(ctx: Context, pal: Palette): View {
        val v = View(ctx)
        v.setBackgroundColor(pal.border)
        v.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ctx.dp(1))
        return v
    }

    fun vspace(ctx: Context, pal: Palette, h: Int): View {
        val v = View(ctx)
        v.layoutParams = LinearLayout.LayoutParams(1, ctx.dp(h))
        return v
    }

    fun hspace(ctx: Context, w: Int): View {
        val v = View(ctx)
        v.layoutParams = LinearLayout.LayoutParams(ctx.dp(w), 1)
        return v
    }
}

/** 用 Canvas 直接绘制的矢量图标视图（不依赖图标字体或 AndroidX） */
class IconView(ctx: Context, var name: String, private val color: Int, sizeDp: Float = 22f, private val strokeDp: Float = 1.9f) : View(ctx) {
    init {
        layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
    }
    fun setIcon(n: String, c: Int) {
        name = n
        paintColor = c
        invalidate()
    }
    private var paintColor = color
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        val s = minOf(w, h)
        val cx = w / 2f
        val cy = h / 2f
        val r = s * 0.36f
        val sw = s * 0.085f * (strokeDp / 1.9f)
        stroke.strokeWidth = sw
        stroke.color = paintColor
        fill.color = paintColor
        val p = Path()
        fun line(x1: Float, y1: Float, x2: Float, y2: Float) = canvas.drawLine(x1, y1, x2, y2, stroke)
        when (name) {
            "compass" -> {
                canvas.drawCircle(cx, cy, r, stroke)
                val a = Path().apply {
                    moveTo(cx + r * 0.42f, cy - r * 0.42f); lineTo(cx + r * 0.1f, cy + r * 0.1f)
                    lineTo(cx - r * 0.42f, cy + r * 0.42f); lineTo(cx - r * 0.1f, cy - r * 0.1f); close()
                }
                canvas.drawPath(a, fill)
            }
            "grid" -> {
                val g = r * 0.78f; val rr = r * 0.34f
                for (sx in intArrayOf(-1, 1)) for (sy in intArrayOf(-1, 1)) {
                    val rf = RectF(cx + sx * g - rr, cy + sy * g - rr, cx + sx * g + rr, cy + sy * g + rr)
                    canvas.drawRoundRect(rf, rr * 0.5f, rr * 0.5f, stroke)
                }
            }
            "swap" -> {
                line(cx - r, cy - r * 0.45f, cx + r, cy - r * 0.45f)
                line(cx + r, cy - r * 0.45f, cx + r * 0.45f, cy - r * 0.95f)
                line(cx - r, cy + r * 0.45f, cx + r, cy + r * 0.45f)
                line(cx - r, cy + r * 0.45f, cx - r * 0.45f, cy + r * 0.95f)
            }
            "sparkle" -> {
                p.moveTo(cx, cy - r * 1.1f)
                p.quadTo(cx + r * 0.12f, cy - r * 0.12f, cx + r * 1.05f, cy)
                p.quadTo(cx + r * 0.12f, cy + r * 0.12f, cx, cy + r * 1.1f)
                p.quadTo(cx - r * 0.12f, cy + r * 0.12f, cx - r * 1.05f, cy)
                p.quadTo(cx - r * 0.12f, cy - r * 0.12f, cx, cy - r * 1.1f)
                p.close(); canvas.drawPath(p, fill)
            }
            "chart" -> {
                val bw = r * 0.34f
                canvas.drawRoundRect(RectF(cx - r, cy + r * 0.25f, cx - r + bw, cy + r), 2f, 2f, fill)
                canvas.drawRoundRect(RectF(cx - bw / 2, cy - r * 0.35f, cx + bw / 2, cy + r), 2f, 2f, fill)
                canvas.drawRoundRect(RectF(cx + r - bw, cy - r, cx + r, cy + r), 2f, 2f, fill)
            }
            "book" -> {
                val rf = RectF(cx - r, cy - r * 0.85f, cx, cy + r * 0.9f)
                canvas.drawRoundRect(rf, r * 0.18f, r * 0.18f, stroke)
                val rf2 = RectF(cx, cy - r * 0.85f, cx + r, cy + r * 0.9f)
                canvas.drawRoundRect(rf2, r * 0.18f, r * 0.18f, stroke)
                line(cx, cy - r * 0.8f, cx, cy + r * 0.85f)
            }
            "heart", "heart_o" -> {
                val hw = r * 1.12f
                p.moveTo(cx, cy + hw * 0.85f)
                p.cubicTo(cx - hw * 1.5f, cy + hw * 0.05f, cx - hw * 0.75f, cy - hw * 0.95f, cx, cy - hw * 0.3f)
                p.cubicTo(cx + hw * 0.75f, cy - hw * 0.95f, cx + hw * 1.5f, cy + hw * 0.05f, cx, cy + hw * 0.85f)
                p.close()
                if (name == "heart") canvas.drawPath(p, fill) else canvas.drawPath(p, stroke)
            }
            "download" -> {
                line(cx, cy - r, cx, cy + r * 0.4f)
                line(cx, cy + r * 0.4f, cx - r * 0.5f, cy - r * 0.1f)
                line(cx, cy + r * 0.4f, cx + r * 0.5f, cy - r * 0.1f)
                line(cx - r * 0.85f, cy + r * 0.9f, cx + r * 0.85f, cy + r * 0.9f)
            }
            "library" -> {
                for (i in -1..1) {
                    val x = cx + i * r * 0.62f
                    canvas.drawRoundRect(RectF(x - r * 0.2f, cy - r * 0.9f, x + r * 0.2f, cy + r * 0.9f), 3f, 3f, if (i == -1) fill else stroke)
                }
            }
            "gear" -> {
                canvas.drawCircle(cx, cy, r * 0.42f, stroke)
                canvas.drawCircle(cx, cy, r * 0.95f, stroke)
                for (i in 0 until 8) {
                    val a = Math.toRadians(i * 45.0)
                    line(cx + r * 0.72f * Math.cos(a).toFloat(), cy + r * 0.72f * Math.sin(a).toFloat(),
                        cx + r * 1.05f * Math.cos(a).toFloat(), cy + r * 1.05f * Math.sin(a).toFloat())
                }
            }
            "refresh" -> {
                val rf = RectF(cx - r, cy - r, cx + r, cy + r)
                canvas.drawArc(rf, -55f, 290f, false, stroke)
                val a = Math.toRadians(-55.0)
                val ex = cx + r * Math.cos(a).toFloat(); val ey = cy + r * Math.sin(a).toFloat()
                line(ex, ey, ex + r * 0.42f, ey - r * 0.06f)
                line(ex, ey, ex - r * 0.05f, ey - r * 0.45f)
            }
            "share" -> {
                canvas.drawCircle(cx - r * 0.8f, cy, r * 0.28f, fill)
                canvas.drawCircle(cx + r * 0.8f, cy - r * 0.75f, r * 0.28f, fill)
                canvas.drawCircle(cx + r * 0.8f, cy + r * 0.75f, r * 0.28f, fill)
                line(cx - r * 0.55f, cy - r * 0.12f, cx + r * 0.55f, cy - r * 0.62f)
                line(cx - r * 0.55f, cy + r * 0.12f, cx + r * 0.55f, cy + r * 0.62f)
            }
            "more" -> {
                canvas.drawCircle(cx, cy - r * 0.86f, r * 0.24f, fill)
                canvas.drawCircle(cx, cy, r * 0.24f, fill)
                canvas.drawCircle(cx, cy + r * 0.86f, r * 0.24f, fill)
            }
            "back" -> {
                line(cx + r * 0.5f, cy - r * 0.85f, cx - r * 0.45f, cy)
                line(cx - r * 0.45f, cy, cx + r * 0.5f, cy + r * 0.85f)
            }
            "next" -> {
                line(cx - r * 0.5f, cy - r * 0.85f, cx + r * 0.45f, cy)
                line(cx + r * 0.45f, cy, cx - r * 0.5f, cy + r * 0.85f)
            }
            "search" -> {
                canvas.drawCircle(cx - r * 0.2f, cy - r * 0.2f, r * 0.68f, stroke)
                line(cx + r * 0.3f, cy + r * 0.3f, cx + r * 0.95f, cy + r * 0.95f)
            }
            "star", "star_o" -> {
                for (i in 0 until 10) {
                    val rad = if (i % 2 == 0) r * 1.08f else r * 0.48f
                    val ang = Math.toRadians(-90.0 + i * 36.0)
                    val x = cx + rad * Math.cos(ang).toFloat(); val y = cy + rad * Math.sin(ang).toFloat()
                    if (i == 0) p.moveTo(x, y) else p.lineTo(x, y)
                }
                p.close()
                if (name == "star") canvas.drawPath(p, fill) else canvas.drawPath(p, stroke)
            }
            "pause" -> {
                canvas.drawRoundRect(RectF(cx - r * 0.62f, cy - r * 0.85f, cx - r * 0.18f, cy + r * 0.85f), 3f, 3f, fill)
                canvas.drawRoundRect(RectF(cx + r * 0.18f, cy - r * 0.85f, cx + r * 0.62f, cy + r * 0.85f), 3f, 3f, fill)
            }
            "play" -> {
                p.moveTo(cx - r * 0.55f, cy - r * 0.85f); p.lineTo(cx + r * 0.8f, cy); p.lineTo(cx - r * 0.55f, cy + r * 0.85f); p.close()
                canvas.drawPath(p, fill)
            }
            "trash" -> {
                line(cx - r * 0.85f, cy - r * 0.62f, cx + r * 0.85f, cy - r * 0.62f)
                line(cx - r * 0.35f, cy - r * 0.62f, cx - r * 0.25f, cy - r * 0.95f)
                line(cx + r * 0.35f, cy - r * 0.62f, cx + r * 0.25f, cy - r * 0.95f)
                line(cx - r * 0.25f, cy - r * 0.95f, cx + r * 0.25f, cy - r * 0.95f)
                canvas.drawRoundRect(RectF(cx - r * 0.62f, cy - r * 0.62f, cx + r * 0.62f, cy + r * 0.92f), 4f, 4f, stroke)
                line(cx - r * 0.2f, cy - r * 0.3f, cx - r * 0.2f, cy + r * 0.55f)
                line(cx + r * 0.2f, cy - r * 0.3f, cx + r * 0.2f, cy + r * 0.55f)
            }
            "check" -> {
                line(cx - r * 0.8f, cy + r * 0.05f, cx - r * 0.2f, cy + r * 0.65f)
                line(cx - r * 0.2f, cy + r * 0.65f, cx + r * 0.85f, cy - r * 0.6f)
            }
            "external" -> {
                line(cx - r * 0.6f, cy + r * 0.6f, cx + r * 0.5f, cy - r * 0.5f)
                line(cx - r * 0.1f, cy - r * 0.75f, cx + r * 0.75f, cy - r * 0.75f)
                line(cx + r * 0.75f, cy - r * 0.75f, cx + r * 0.75f, cy + r * 0.1f)
            }
            "close" -> {
                line(cx - r * 0.7f, cy - r * 0.7f, cx + r * 0.7f, cy + r * 0.7f)
                line(cx + r * 0.7f, cy - r * 0.7f, cx - r * 0.7f, cy + r * 0.7f)
            }
            "code" -> {
                line(cx - r * 0.45f, cy - r * 0.6f, cx - r * 1.0f, cy)
                line(cx - r * 1.0f, cy, cx - r * 0.45f, cy + r * 0.6f)
                line(cx + r * 0.45f, cy - r * 0.6f, cx + r * 1.0f, cy)
                line(cx + r * 1.0f, cy, cx + r * 0.45f, cy + r * 0.6f)
                line(cx + r * 0.18f, cy - r * 0.85f, cx - r * 0.18f, cy + r * 0.85f)
            }
            "user" -> {
                canvas.drawCircle(cx, cy - r * 0.38f, r * 0.42f, if (name == "user") stroke else fill)
                val rf = RectF(cx - r * 0.85f, cy + r * 0.2f, cx + r * 0.85f, cy + r * 1.5f)
                canvas.drawArc(rf, 180f, 180f, false, stroke)
            }
            "plus" -> {
                line(cx - r * 0.8f, cy, cx + r * 0.8f, cy)
                line(cx, cy - r * 0.8f, cx, cy + r * 0.8f)
            }
            "flame" -> {
                p.moveTo(cx, cy - r * 1.05f)
                p.cubicTo(cx + r * 0.2f, cy - r * 0.4f, cx + r, cy - r * 0.1f, cx + r * 0.62f, cy + r * 0.6f)
                p.cubicTo(cx + r * 0.4f, cy + r * 1.05f, cx - r * 0.5f, cy + r * 1.0f, cx - r * 0.62f, cy + r * 0.45f)
                p.cubicTo(cx - r * 0.72f, cy - r * 0.05f, cx - r * 0.25f, cy - r * 0.35f, cx, cy - r * 1.05f)
                p.close(); canvas.drawPath(p, fill)
            }
            else -> canvas.drawCircle(cx, cy, r * 0.7f, stroke)
        }
    }
}

fun Context.iconView(name: String, color: Int, sizeDp: Float = 22f): IconView = IconView(this, name, color, sizeDp)