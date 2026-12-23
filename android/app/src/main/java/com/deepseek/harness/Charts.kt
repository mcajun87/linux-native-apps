package com.deepseek.harness

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import kotlin.math.max
import kotlin.math.roundToInt

class BarChartView(ctx: Context, private val labels: List<String>, private val tokens: List<Double>, private val costs: List<Double>) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG); private val dens = resources.displayMetrics.density
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas); val w = width.toFloat(); val h = height.toFloat(); val left = 46 * dens; val right = w - 44 * dens; val top = 8 * dens; val bottom = h - 22 * dens
        val maxV = max(1.0, tokens.maxOrNull() ?: 1.0)
        p.color = Color.parseColor("#E5E8EF"); p.strokeWidth = 1 * dens; p.textSize = 10 * dens
        for (i in 0..3) { val y = top + (bottom - top) * i / 3f; canvas.drawLine(left, y, right, y, p); p.color = Color.parseColor("#8A91A0"); p.textAlign = Paint.Align.RIGHT; canvas.drawText(fmt(maxV * (3 - i) / 3.0), left - 6 * dens, y + 3 * dens, p); p.textAlign = Paint.Align.LEFT; canvas.drawText("¥" + "%.2f".format(maxOf(costs.maxOrNull() ?: 0.0, 0.01) * (3 - i) / 3.0), right + 4 * dens, y + 3 * dens, p); p.color = Color.parseColor("#E5E8EF") }
        val n = labels.size.coerceAtLeast(1); val slot = (right - left) / n; val bw = slot * 0.24f
        for (i in labels.indices) {
            val cx = left + slot * i + slot / 2f; val th = ((tokens.getOrElse(i) { 0.0 } / maxV) * (bottom - top)).toFloat(); val cMax = max(0.01, costs.maxOrNull() ?: 0.01); val ch = ((costs.getOrElse(i) { 0.0 } / cMax) * (bottom - top)).toFloat()
            p.color = Color.parseColor("#4C8DF6"); if (th > 0) canvas.drawRoundRect(RectF(cx - bw - 1 * dens, bottom - th, cx - 1 * dens, bottom), 3 * dens, 3 * dens, p)
            p.color = Color.parseColor("#2ECC71"); if (ch > 0) canvas.drawRoundRect(RectF(cx + 1 * dens, bottom - ch, cx + bw + 1 * dens, bottom), 3 * dens, 3 * dens, p)
            p.color = Color.parseColor("#7A8292"); p.textAlign = Paint.Align.CENTER; canvas.drawText(labels[i], cx, bottom + 14 * dens, p); p.textAlign = Paint.Align.LEFT
        }
    }
    private fun fmt(v: Double): String = if (v >= 1_000_000) "%.1fM".format(v / 1_000_000) else if (v >= 1000) "%.1fk".format(v / 1000) else "%.0f".format(v)
}

class HeatmapView(ctx: Context, private val values: List<Int>) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG); private val dens = resources.displayMetrics.density
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas); val w = width.toFloat(); val h = height.toFloat(); val cols = 12; val rows = 7
        val left = 44 * dens; val top = 16 * dens; val gap = 4 * dens; val cell = minOf((w - left - 8 * dens - gap * (cols - 1)) / cols, (h - top - 6 * dens - gap * (rows - 1)) / rows)
        p.textSize = 10 * dens; p.color = Color.parseColor("#8A91A0"); p.textAlign = Paint.Align.CENTER
        canvas.drawText("11月", left + cell * 2.5f, top - 4 * dens, p); canvas.drawText("12月", left + cell * 6.5f, top - 4 * dens, p)
        p.textAlign = Paint.Align.RIGHT; canvas.drawText("星期一", left - 6 * dens, top + cell * 1.5f, p); canvas.drawText("星期三", left - 6 * dens, top + cell * 3.5f, p); canvas.drawText("星期五", left - 6 * dens, top + cell * 5.5f, p)
        val maxV = max(1, values.maxOrNull() ?: 1)
        for (idx in 0 until cols * rows) { val v = values.getOrElse(idx) { 0 }; val x = left + (idx / rows) * (cell + gap); val y = top + (idx % rows) * (cell + gap); val alpha = if (v <= 0) 0 else (60 + 195 * v / maxV).coerceIn(60, 255); p.color = if (v <= 0) Color.parseColor("#EDEFF3") else Color.argb(alpha, 59, 130, 246); canvas.drawRoundRect(RectF(x, y, x + cell, y + cell), 4 * dens, 4 * dens, p) }
    }
}

class DonutView(ctx: Context, private val parts: List<Float>, private val colors: List<Int>, private val center: String, private val sub: String) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG); private val dens = resources.displayMetrics.density
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas); val cx = width / 2f; val cy = height / 2f; val r = minOf(width, height) / 2f - 12 * dens; val stroke = 16 * dens
        p.style = Paint.Style.STROKE; p.strokeWidth = stroke; p.strokeCap = Paint.Cap.BUTT
        val total = parts.sum().coerceAtLeast(0.0001f); var start = -90f
        for (i in parts.indices) { val sweep = 360f * parts[i] / total; p.color = colors.getOrElse(i) { Color.LTGRAY }; if (sweep > 0.4f) canvas.drawArc(RectF(cx - r, cy - r, cx + r, cy + r), start, max(0.8f, sweep - 1.5f), false, p); start += sweep }
        p.style = Paint.Style.FILL; p.textAlign = Paint.Align.CENTER; p.color = Color.parseColor("#181A20"); p.isFakeBoldText = true; p.textSize = 14 * dens; canvas.drawText(center, cx, cy + 3 * dens, p); p.isFakeBoldText = false; p.color = Color.parseColor("#8A91A0"); p.textSize = 9.5f * dens; canvas.drawText(sub, cx, cy + 17 * dens, p)
    }
}
