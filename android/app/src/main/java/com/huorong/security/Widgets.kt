package com.huorong.security

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.view.View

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
