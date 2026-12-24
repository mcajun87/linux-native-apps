package com.huorong.security

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import kotlin.math.cos
import kotlin.math.sin

class ScoreRingView(ctx: Context, private val accent: Int, private val textColor: Int, private val subColor: Int, private val targetScore: Int, private val label: String) : View(ctx) {
    var fraction = 1f; private val p = Paint(Paint.ANTI_ALIAS_FLAG); private val dens = resources.displayMetrics.density
    fun setFrac(f: Float) { fraction = f.coerceIn(0f, 1f); invalidate() }
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas); val w = width.toFloat(); val h = height.toFloat(); val cx = w / 2f; val cy = h / 2f; val r = minOf(w, h) / 2f - 16 * dens
        p.style = Paint.Style.FILL; p.shader = RadialGradient(cx, cy, r * 1.05f, intArrayOf(Color.argb(70, Color.red(accent), Color.green(accent), Color.blue(accent)), Color.argb(25, Color.red(accent), Color.green(accent), Color.blue(accent)), Color.argb(0, Color.red(accent), Color.green(accent), Color.blue(accent))), floatArrayOf(0f, 0.72f, 1f), Shader.TileMode.CLAMP)
        canvas.drawCircle(cx, cy, r, p); p.shader = null
        p.style = Paint.Style.STROKE; p.strokeWidth = 3 * dens; p.color = Color.argb(38, Color.red(accent), Color.green(accent), Color.blue(accent)); canvas.drawCircle(cx, cy, r * 0.82f, p)
        p.strokeCap = Paint.Cap.ROUND; p.strokeWidth = 12 * dens; p.color = accent; val rr = r * 0.70f
        canvas.drawArc(RectF(cx - rr, cy - rr, cx + rr, cy + rr), -90f, 360f * fraction, false, p)
        val shown = (targetScore * fraction).toInt()
        p.style = Paint.Style.FILL; p.textAlign = Paint.Align.CENTER; p.color = textColor; p.isFakeBoldText = true; p.textSize = 58 * dens
        val ty = cy + 8 * dens; canvas.drawText("$shown", cx, ty, p)
        p.isFakeBoldText = false; p.color = subColor; p.textSize = 13 * dens; canvas.drawText(label, cx, cy + 34 * dens, p)
    }
}

class HeroBgView(ctx: Context, private val topColor: Int, private val bottomColor: Int, private val waveColor: Int, private val wave: Boolean = true, private val mountains: Boolean = true) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val d = resources.displayMetrics.density
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        if (w <= 0f || h <= 0f) return
        p.style = Paint.Style.FILL
        p.shader = android.graphics.LinearGradient(0f, 0f, w * 0.25f, h, intArrayOf(topColor, bottomColor), null, android.graphics.Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, w, h, p); p.shader = null
        if (mountains) {
            val old = p.color
            p.color = Color.argb(16, 255, 255, 255)
            val m1 = Path(); m1.moveTo(w * 0.02f, h * 0.82f); m1.lineTo(w * 0.30f, h * 0.36f); m1.lineTo(w * 0.58f, h * 0.86f); m1.close(); canvas.drawPath(m1, p)
            val m2 = Path(); m2.moveTo(w * 0.44f, h * 0.88f); m2.lineTo(w * 0.76f, h * 0.30f); m2.lineTo(w * 1.04f, h * 0.72f); m2.close(); canvas.drawPath(m2, p)
            p.color = Color.argb(10, 255, 255, 255)
            canvas.drawCircle(w * 0.86f, h * 0.16f, 90f * d, p)
            canvas.drawCircle(w * 0.08f, h * 0.55f, 64f * d, p)
            p.color = old
        }
        if (wave) {
            p.color = waveColor
            val path = Path()
            val base = h - 18f * d
            path.moveTo(0f, base + 4f * d)
            path.cubicTo(w * 0.22f, base - 14f * d, w * 0.40f, base + 14f * d, w * 0.62f, base - 2f * d)
            path.cubicTo(w * 0.78f, base - 12f * d, w * 0.92f, base - 8f * d, w, base - 18f * d)
            path.lineTo(w, h); path.lineTo(0f, h); path.close()
            canvas.drawPath(path, p)
        }
    }
}

/** 防护指数弧形仪表盘（使用 M3 动态主题色，不依赖渐变头图） */
class ProtectGaugeView(ctx: Context, private val value: Int, private val status: String, private val accent: Int, private val textColor: Int, private val subColor: Int, private val trackColor: Int) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val d = resources.displayMetrics.density
    private fun rgba(c: Int, a: Int): Int = Color.argb(a, Color.red(c), Color.green(c), Color.blue(c))
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat(); if (w <= 0f || h <= 0f) return
        val cx = w / 2f; val cy = h * 0.50f; val r = minOf(w * 0.32f, h * 0.36f)
        val rect = RectF(cx - r, cy - r, cx + r, cy + r)
        p.style = Paint.Style.STROKE; p.strokeCap = Paint.Cap.ROUND; p.strokeWidth = 10 * d
        p.color = trackColor; canvas.drawArc(rect, 150f, 240f, false, p)
        p.color = accent; canvas.drawArc(rect, 150f, 240f * (value / 1000f).coerceIn(0f, 1f), false, p)
        val labels = listOf("0", "250", "500", "750", "1000")
        p.style = Paint.Style.FILL; p.textAlign = Paint.Align.CENTER; p.textSize = 9.5f * d
        for (i in 0..4) {
            val a = Math.toRadians((150.0 + 240.0 * i / 4.0)).toFloat()
            val px = cx + (r + 16 * d) * cos(a); val py = cy + (r + 16 * d) * sin(a)
            p.color = rgba(subColor, 150); canvas.drawCircle(px, py, 2.4f * d, p)
            p.color = rgba(subColor, 130); canvas.drawText(labels[i], px + sin(a) * 14 * d, py - cos(a) * 12 * d + 3 * d, p)
        }
        p.color = rgba(subColor, 200); p.textSize = 12.5f * d; canvas.drawText("防护指数", cx, cy - 34 * d, p)
        p.color = textColor; p.isFakeBoldText = true; p.textSize = 56 * d; canvas.drawText("$value", cx, cy + 24 * d, p)
        p.isFakeBoldText = false; p.textSize = 15 * d; p.color = accent; canvas.drawText(status, cx, cy + 52 * d, p)
    }
}
