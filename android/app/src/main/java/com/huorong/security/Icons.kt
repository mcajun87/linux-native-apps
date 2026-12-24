package com.huorong.security

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.View
import kotlin.math.cos
import kotlin.math.sin

/**
 * 统一线条/双色调图标（Canvas 自绘，无 emoji、无位图资源）。
 * 参照 360 手机卫士、腾讯手机管家、小米手机管家的彩色圆角图标底+线性图形语言。
 */
class IconView(ctx: Context, var name: String, var color: Int, var boxBg: Int = 0, var circle: Boolean = false) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val d = resources.displayMetrics.density

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        if (w <= 0f || h <= 0f) return
        val cx = w / 2f; val cy = h / 2f
        if (boxBg != 0) {
            p.style = Paint.Style.FILL; p.color = boxBg
            if (circle) canvas.drawCircle(cx, cy, minOf(w, h) / 2f, p) else canvas.drawRoundRect(RectF(0f, 0f, w, h), w * 0.29f, w * 0.29f, p)
        }
        val s = minOf(w, h) * 0.27f
        val sw = (s * 0.20f).coerceAtLeast(1.6f * d)
        p.style = Paint.Style.STROKE; p.strokeWidth = sw; p.strokeCap = Paint.Cap.ROUND; p.strokeJoin = Paint.Join.ROUND; p.color = color
        fun x(v: Float) = cx + v * s
        fun y(v: Float) = cy + v * s
        fun line(a: Float, b: Float, c: Float, e: Float) { canvas.drawLine(x(a), y(b), x(c), y(e), p) }
        fun fillPath(path: Path) { val old = p.style; p.style = Paint.Style.FILL; canvas.drawPath(path, p); p.style = old }
        fun poly(vararg pts: Float, close: Boolean = false): Path {
            val path = Path(); path.moveTo(x(pts[0]), y(pts[1]))
            var i = 2; while (i + 1 < pts.size) { path.lineTo(x(pts[i]), y(pts[i + 1])); i += 2 }
            if (close) path.close(); return path
        }
        when (name) {
            "shield" -> {
                val path = poly(0f, -0.98f, 0.78f, -0.66f, 0.72f, 0.08f, 0.42f, 0.66f, 0f, 0.96f, -0.42f, 0.66f, -0.72f, 0.08f, -0.78f, -0.66f, close = true)
                canvas.drawPath(path, p)
                canvas.drawPath(poly(-0.30f, 0.02f, -0.08f, 0.25f, 0.36f, -0.25f), p)
            }
            "scan" -> {
                val path = poly(0f, -0.98f, 0.78f, -0.66f, 0.72f, 0.08f, 0.42f, 0.66f, 0f, 0.96f, -0.42f, 0.66f, -0.72f, 0.08f, -0.78f, -0.66f, close = true)
                canvas.drawPath(path, p)
                canvas.drawPath(poly(-0.30f, 0.02f, -0.08f, 0.25f, 0.36f, -0.25f), p)
            }
            "clean" -> {
                p.strokeWidth = sw * 1.25f
                line(0.72f, -0.92f, 0.04f, -0.06f)
                p.strokeWidth = sw
                val b = poly(-0.38f, -0.14f, 0.34f, -0.14f, 0.62f, 0.72f, -0.62f, 0.72f, close = true)
                canvas.drawPath(b, p)
                line(-0.28f, 0.18f, -0.36f, 0.56f); line(0.02f, 0.18f, 0.02f, 0.56f); line(0.3f, 0.18f, 0.38f, 0.56f)
            }
            "battery" -> {
                val old = p.style
                p.style = Paint.Style.STROKE
                canvas.drawRoundRect(RectF(x(-0.55f), y(-0.58f), x(0.55f), y(0.66f)), s * 0.16f, s * 0.16f, p)
                p.style = Paint.Style.FILL
                canvas.drawRoundRect(RectF(x(0.18f), y(-0.76f), x(0.38f), y(-0.55f)), s * 0.06f, s * 0.06f, p)
                canvas.drawRoundRect(RectF(x(-0.35f), y(-0.06f), x(0.35f), y(0.48f)), s * 0.08f, s * 0.08f, p)
                p.style = old
            }
            "bolt" -> {
                val path = poly(0.22f, -0.98f, -0.58f, 0.04f, -0.06f, 0.04f, -0.22f, 0.98f, 0.58f, -0.18f, 0.06f, -0.18f, close = true)
                fillPath(path)
            }
            "lock" -> {
                canvas.drawRoundRect(RectF(x(-0.58f), y(-0.08f), x(0.58f), y(0.78f)), s * 0.16f, s * 0.16f, p)
                val arc = RectF(x(-0.36f), y(-0.72f), x(0.36f), y(0.08f))
                canvas.drawArc(arc, 180f, 180f, false, p)
                line(-0.36f, -0.30f, -0.36f, -0.08f); line(0.36f, -0.30f, 0.36f, -0.08f)
                p.style = Paint.Style.FILL
                canvas.drawCircle(x(0f), y(0.32f), s * 0.10f, p)
                p.style = Paint.Style.STROKE
            }
            "apps" -> {
                val r = 0.15f * s
                for (yy in listOf(-0.62f, 0.10f)) for (xx in listOf(-0.62f, 0.10f)) canvas.drawRoundRect(RectF(x(xx), y(yy), x(xx + 0.52f), y(yy + 0.52f)), r, r, p)
            }
            "grid" -> {
                p.style = Paint.Style.FILL
                for (yy in listOf(-0.62f, -0.12f, 0.38f)) for (xx in listOf(-0.62f, -0.12f, 0.38f)) {
                    canvas.drawRoundRect(RectF(x(xx), y(yy), x(xx + 0.24f), y(yy + 0.24f)), s * 0.07f, s * 0.07f, p)
                }
                p.style = Paint.Style.STROKE
            }
            "gear" -> {
                canvas.drawCircle(cx, cy, s * 0.34f, p)
                for (i in 0 until 8) {
                    val a = Math.PI * i / 4.0
                    line((cos(a) * 0.56).toFloat(), (sin(a) * 0.56).toFloat(), (cos(a) * 0.86).toFloat(), (sin(a) * 0.86).toFloat())
                }
            }
            "home" -> {
                canvas.drawPath(poly(0f, -0.84f, -0.84f, -0.06f, -0.56f, -0.06f, -0.56f, 0.72f, 0.56f, 0.72f, 0.56f, -0.06f, 0.84f, -0.06f, close = true), p)
                canvas.drawRoundRect(RectF(x(-0.18f), y(0.2f), x(0.18f), y(0.72f)), s * 0.05f, s * 0.05f, p)
            }
            "chevron" -> canvas.drawPath(poly(-0.28f, -0.5f, 0.22f, 0f, -0.28f, 0.5f), p)
            "check" -> canvas.drawPath(poly(-0.62f, 0.02f, -0.18f, 0.46f, 0.64f, -0.44f), p)
            "warn" -> {
                canvas.drawPath(poly(0f, -0.78f, 0.86f, 0.66f, -0.86f, 0.66f, close = true), p)
                line(0f, -0.25f, 0f, 0.24f)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(0f), y(0.46f), s * 0.08f, p); p.style = Paint.Style.STROKE
            }
            "trash" -> {
                line(-0.72f, -0.52f, 0.72f, -0.52f); line(-0.26f, -0.52f, -0.18f, -0.76f); line(0.18f, -0.76f, 0.26f, -0.52f)
                canvas.drawRoundRect(RectF(x(-0.54f), y(-0.38f), x(0.54f), y(0.76f)), s * 0.12f, s * 0.12f, p)
                line(-0.18f, 0f, -0.18f, 0.46f); line(0.18f, 0f, 0.18f, 0.46f)
            }
            "folder" -> {
                val path = Path(); path.moveTo(x(-0.82f), y(-0.56f)); path.lineTo(x(-0.12f), y(-0.56f)); path.lineTo(x(0.10f), y(-0.28f)); path.lineTo(x(0.82f), y(-0.28f)); path.lineTo(x(0.82f), y(0.68f)); path.lineTo(x(-0.82f), y(0.68f)); path.close()
                canvas.drawPath(path, p)
            }
            "network" -> {
                val r = RectF(x(-0.84f), y(-0.52f), x(0.84f), y(1.16f))
                canvas.drawArc(r, 225f, 90f, false, p)
                val r2 = RectF(x(-0.52f), y(-0.20f), x(0.52f), y(0.84f))
                canvas.drawArc(r2, 225f, 90f, false, p)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(0f), y(0.56f), s * 0.12f, p); p.style = Paint.Style.STROKE
            }
            "apk" -> {
                canvas.drawRoundRect(RectF(x(-0.72f), y(-0.64f), x(0.72f), y(0.68f)), s * 0.22f, s * 0.22f, p)
                p.style = Paint.Style.FILL; p.textAlign = Paint.Align.CENTER; p.isFakeBoldText = true; p.textSize = s * 0.52f
                canvas.drawText("APK", cx, cy + s * 0.20f, p)
                p.isFakeBoldText = false; p.style = Paint.Style.STROKE
            }
            "video" -> {
                canvas.drawRoundRect(RectF(x(-0.82f), y(-0.56f), x(0.82f), y(0.62f)), s * 0.18f, s * 0.18f, p)
                val tri = poly(-0.18f, -0.24f, -0.18f, 0.30f, 0.34f, 0.03f, close = true)
                fillPath(tri)
            }
            "photo" -> {
                canvas.drawRoundRect(RectF(x(-0.82f), y(-0.66f), x(0.82f), y(0.68f)), s * 0.15f, s * 0.15f, p)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(-0.42f), y(-0.28f), s * 0.13f, p); p.style = Paint.Style.STROKE
                canvas.drawPath(poly(-0.68f, 0.48f, -0.18f, -0.02f, 0.16f, 0.34f, 0.42f, 0.08f, 0.72f, 0.48f), p)
            }
            "speed" -> {
                val rr = RectF(x(-0.82f), y(-0.66f), x(0.82f), y(0.92f))
                canvas.drawArc(rr, 190f, 160f, false, p)
                line(0f, 0.30f, 0.42f, -0.28f)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(0f), y(0.30f), s * 0.13f, p); p.style = Paint.Style.STROKE
            }
            "storage" -> {
                canvas.drawRoundRect(RectF(x(-0.78f), y(-0.64f), x(0.78f), y(-0.08f)), s * 0.16f, s * 0.16f, p)
                canvas.drawRoundRect(RectF(x(-0.78f), y(0.08f), x(0.78f), y(0.64f)), s * 0.16f, s * 0.16f, p)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(-0.48f), y(-0.36f), s * 0.08f, p); canvas.drawCircle(x(-0.48f), y(0.36f), s * 0.08f, p); p.style = Paint.Style.STROKE
            }
            "file" -> {
                val path = Path(); path.moveTo(x(-0.58f), y(-0.82f)); path.lineTo(x(0.16f), y(-0.82f)); path.lineTo(x(0.58f), y(-0.4f)); path.lineTo(x(0.58f), y(0.82f)); path.lineTo(x(-0.58f), y(0.82f)); path.close()
                canvas.drawPath(path, p)
                canvas.drawPath(poly(0.16f, -0.82f, 0.16f, -0.4f, 0.58f, -0.4f), p)
                line(-0.30f, 0.10f, 0.30f, 0.10f); line(-0.30f, 0.44f, 0.30f, 0.44f)
            }
            "info" -> {
                canvas.drawCircle(cx, cy, s * 0.82f, p); line(0f, -0.10f, 0f, 0.42f); p.style = Paint.Style.FILL; canvas.drawCircle(x(0f), y(-0.42f), s * 0.09f, p); p.style = Paint.Style.STROKE
            }
            "wechat" -> {
                canvas.drawRoundRect(RectF(x(-0.82f), y(-0.64f), x(0.82f), y(0.42f)), s * 0.36f, s * 0.36f, p)
                canvas.drawPath(poly(-0.28f, 0.40f, -0.46f, 0.78f, 0.08f, 0.40f), p)
                p.style = Paint.Style.FILL; canvas.drawCircle(x(-0.28f), y(-0.12f), s * 0.10f, p); canvas.drawCircle(x(0.26f), y(-0.12f), s * 0.10f, p); p.style = Paint.Style.STROKE
            }
            "qq" -> {
                canvas.drawCircle(x(0f), y(-0.10f), s * 0.62f, p)
                canvas.drawArc(RectF(x(-0.56f), y(-0.58f), x(0.56f), y(0.40f)), 200f, 140f, false, p)
                line(-0.34f, 0.42f, -0.38f, 0.78f); line(0.34f, 0.42f, 0.38f, 0.78f)
            }
            "temp" -> {
                canvas.drawRoundRect(RectF(x(-0.24f), y(-0.84f), x(0.24f), y(0.32f)), s * 0.24f, s * 0.24f, p)
                canvas.drawCircle(x(0f), y(0.50f), s * 0.36f, p)
                line(0f, -0.40f, 0f, 0.36f)
            }
            "permission" -> {
                canvas.drawCircle(x(0f), y(-0.38f), s * 0.32f, p)
                val path = Path(); path.moveTo(x(-0.68f), y(0.76f)); path.quadTo(x(-0.68f), y(0.08f), x(0f), y(0.08f)); path.quadTo(x(0.68f), y(0.08f), x(0.68f), y(0.76f))
                canvas.drawPath(path, p)
            }
            "shield_plus" -> {
                val path = poly(0f, -0.98f, 0.78f, -0.66f, 0.72f, 0.08f, 0.42f, 0.66f, 0f, 0.96f, -0.42f, 0.66f, -0.72f, 0.08f, -0.78f, -0.66f, close = true)
                canvas.drawPath(path, p); line(0f, -0.30f, 0f, 0.34f); line(-0.34f, 0.02f, 0.34f, 0.02f)
            }
            "toolbox" -> {
                canvas.drawRoundRect(RectF(x(-0.82f), y(-0.42f), x(0.82f), y(0.76f)), s * 0.16f, s * 0.16f, p)
                canvas.drawRoundRect(RectF(x(-0.36f), y(-0.78f), x(0.36f), y(-0.42f)), s * 0.12f, s * 0.12f, p)
                line(-0.82f, 0.12f, 0.82f, 0.12f)
            }
            "user" -> {
                canvas.drawCircle(x(0f), y(-0.42f), s * 0.40f, p)
                val path = Path(); path.moveTo(x(-0.78f), y(0.82f)); path.quadTo(x(-0.78f), y(0.10f), x(0f), y(0.10f)); path.quadTo(x(0.78f), y(0.10f), x(0.78f), y(0.82f))
                canvas.drawPath(path, p)
            }
            "bell" -> {
                val path = Path(); path.moveTo(x(-0.64f), y(0.42f)); path.lineTo(x(-0.52f), y(0.18f)); path.lineTo(x(-0.52f), y(-0.22f)); path.quadTo(x(-0.52f), y(-0.80f), x(0f), y(-0.80f)); path.quadTo(x(0.52f), y(-0.80f), x(0.52f), y(-0.22f)); path.lineTo(x(0.52f), y(0.18f)); path.lineTo(x(0.64f), y(0.42f)); path.close()
                canvas.drawPath(path, p); canvas.drawArc(RectF(x(-0.18f), y(0.40f), x(0.18f), y(0.80f)), 0f, 180f, false, p)
            }
            "rocket" -> {
                val path = Path(); path.moveTo(x(0f), y(-0.96f)); path.quadTo(x(0.58f), y(-0.42f), x(0.44f), y(0.34f)); path.lineTo(x(-0.44f), y(0.34f)); path.quadTo(x(-0.58f), y(-0.42f), x(0f), y(-0.96f)); path.close()
                canvas.drawPath(path, p); canvas.drawCircle(x(0f), y(-0.30f), s * 0.18f, p)
                line(-0.44f, 0.02f, -0.80f, 0.46f); line(-0.80f, 0.46f, -0.46f, 0.34f)
                line(0.44f, 0.02f, 0.80f, 0.46f); line(0.80f, 0.46f, 0.46f, 0.34f)
                line(-0.26f, 0.58f, 0f, 0.92f); line(0.26f, 0.58f, 0f, 0.92f)
            }
            "refresh" -> {
                val r = RectF(x(-0.72f), y(-0.72f), x(0.72f), y(0.72f))
                canvas.drawArc(r, -60f, 290f, false, p)
                canvas.drawPath(poly(0.32f, -0.82f, 0.86f, -0.50f, 0.36f, -0.22f), p)
            }
            else -> canvas.drawCircle(cx, cy, s * 0.72f, p)
        }
    }
}