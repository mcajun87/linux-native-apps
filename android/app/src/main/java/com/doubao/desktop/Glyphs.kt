package com.doubao.desktop

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.View

class GlyphView(context: Context, val glyph: String, val tint: Int, val strokeDp: Float = 1.9f) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val size = minOf(width, height).toFloat()
        if (size <= 0f) return
        canvas.save()
        canvas.translate((width - size) / 2f, (height - size) / 2f)
        canvas.scale(size / 24f, size / 24f)
        paint.color = tint
        paint.strokeWidth = strokeDp
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        paint.style = Paint.Style.STROKE
        drawGlyph(canvas)
        canvas.restore()
    }

    private fun fill(canvas: Canvas, block: () -> Unit) { paint.style = Paint.Style.FILL; block(); paint.style = Paint.Style.STROKE }
    private fun ln(c: Canvas, x1: Float, y1: Float, x2: Float, y2: Float) { c.drawLine(x1, y1, x2, y2, paint) }
    private fun poly(c: Canvas, vararg p: Float) { val path = Path(); path.moveTo(p[0], p[1]); var i = 2; while (i + 1 < p.size) { path.lineTo(p[i], p[i + 1]); i += 2 }; c.drawPath(path, paint) }
    private fun circ(c: Canvas, cx: Float, cy: Float, r: Float, filled: Boolean = false) {
        if (filled) fill(c) { c.drawCircle(cx, cy, r, paint) } else c.drawCircle(cx, cy, r, paint)
    }
    private fun rrect(c: Canvas, l: Float, t: Float, r: Float, b: Float, rad: Float, filled: Boolean = false) {
        val rect = RectF(l, t, r, b)
        if (filled) fill(c) { c.drawRoundRect(rect, rad, rad, paint) } else c.drawRoundRect(rect, rad, rad, paint)
    }

    private fun drawGlyph(c: Canvas) {
        when (glyph) {
            "menu" -> { ln(c, 4f, 7f, 20f, 7f); ln(c, 4f, 12f, 20f, 12f); ln(c, 4f, 17f, 15f, 17f) }
            "edit" -> { rrect(c, 4f, 4f, 20f, 20f, 4f); ln(c, 8f, 16f, 9.2f, 12.2f); ln(c, 9.2f, 12.2f, 16f, 5.4f); ln(c, 16f, 5.4f, 18.6f, 8f); ln(c, 18.6f, 8f, 11.8f, 14.8f); ln(c, 11.8f, 14.8f, 8f, 16f) }
            "search" -> { circ(c, 10.5f, 10.5f, 6.2f); ln(c, 15.3f, 15.3f, 20.5f, 20.5f) }
            "more" -> { circ(c, 5f, 12f, 1.5f, true); circ(c, 12f, 12f, 1.5f, true); circ(c, 19f, 12f, 1.5f, true) }
            "moreV" -> { circ(c, 12f, 5f, 1.5f, true); circ(c, 12f, 12f, 1.5f, true); circ(c, 12f, 19f, 1.5f, true) }
            "chevronRight" -> poly(c, 9f, 4.5f, 16.5f, 12f, 9f, 19.5f)
            "chevronDown" -> poly(c, 5f, 9f, 12f, 16f, 19f, 9f)
            "chevronUp" -> poly(c, 5f, 15f, 12f, 8f, 19f, 15f)
            "plus" -> { ln(c, 12f, 5f, 12f, 19f); ln(c, 5f, 12f, 19f, 12f) }
            "minus" -> ln(c, 5f, 12f, 19f, 12f)
            "close" -> { ln(c, 6f, 6f, 18f, 18f); ln(c, 18f, 6f, 6f, 18f) }
            "check" -> poly(c, 4.5f, 12.5f, 9.5f, 17.5f, 19.5f, 6.5f)
            "chat" -> { val p = Path(); p.moveTo(5f, 5f); p.lineTo(19f, 5f); p.quadTo(21f, 5f, 21f, 7f); p.lineTo(21f, 15f); p.quadTo(21f, 17f, 19f, 17f); p.lineTo(11f, 17f); p.lineTo(6f, 21f); p.lineTo(6f, 17f); p.quadTo(3f, 17f, 3f, 15f); p.lineTo(3f, 7f); p.quadTo(3f, 5f, 5f, 5f); c.drawPath(p, paint); ln(c, 7f, 10f, 17f, 10f); ln(c, 7f, 13f, 14f, 13f) }
            "folder" -> { val p = Path(); p.moveTo(3f, 7f); p.quadTo(3f, 5f, 5f, 5f); p.lineTo(9.5f, 5f); p.lineTo(12f, 8f); p.lineTo(19f, 8f); p.quadTo(21f, 8f, 21f, 10f); p.lineTo(21f, 18f); p.quadTo(21f, 20f, 19f, 20f); p.lineTo(5f, 20f); p.quadTo(3f, 20f, 3f, 18f); p.close(); c.drawPath(p, paint) }
            "clock" -> { circ(c, 12f, 12f, 8.5f); poly(c, 12f, 7f, 12f, 12f, 15.5f, 14f) }
            "layers" -> { poly(c, 12f, 3f, 21f, 8f, 12f, 13f, 3f, 8f, 12f, 3f); poly(c, 3f, 12f, 12f, 17f, 21f, 12f); poly(c, 3f, 16f, 12f, 21f, 21f, 16f) }
            "grid" -> { rrect(c, 4f, 4f, 10.5f, 10.5f, 2.2f); rrect(c, 13.5f, 4f, 20f, 10.5f, 2.2f); rrect(c, 4f, 13.5f, 10.5f, 20f, 2.2f); rrect(c, 13.5f, 13.5f, 20f, 20f, 2.2f) }
            "sparkle" -> { poly(c, 12f, 2.5f, 14.6f, 9.4f, 21.5f, 12f, 14.6f, 14.6f, 12f, 21.5f, 9.4f, 14.6f, 2.5f, 12f, 9.4f, 9.4f, 12f, 2.5f); ln(c, 18f, 3f, 18f, 7f); ln(c, 16f, 5f, 20f, 5f) }
            "book" -> { val p = Path(); p.moveTo(4f, 5f); p.quadTo(8f, 4f, 12f, 6f); p.quadTo(16f, 4f, 20f, 5f); p.lineTo(20f, 19f); p.quadTo(16f, 18f, 12f, 20f); p.quadTo(8f, 18f, 4f, 19f); p.close(); c.drawPath(p, paint); ln(c, 12f, 6f, 12f, 20f) }
            "bell" -> { val p = Path(); p.moveTo(6f, 17f); p.lineTo(6f, 11f); p.quadTo(6f, 6f, 12f, 6f); p.quadTo(18f, 6f, 18f, 11f); p.lineTo(18f, 17f); p.lineTo(20f, 19f); p.lineTo(4f, 19f); p.close(); c.drawPath(p, paint); ln(c, 10f, 21f, 14f, 21f) }
            "settings" -> { circ(c, 12f, 12f, 3.2f); circ(c, 12f, 12f, 6.8f); for (i in 0 until 8) { val a = Math.PI * i / 4.0; val x1 = 12 + (7.8 * Math.cos(a)).toFloat(); val y1 = 12 + (7.8 * Math.sin(a)).toFloat(); val x2 = 12 + (9.8 * Math.cos(a)).toFloat(); val y2 = 12 + (9.8 * Math.sin(a)).toFloat(); ln(c, x1, y1, x2, y2) } }
            "user" -> { circ(c, 12f, 8f, 3.8f); val p = Path(); p.moveTo(4.5f, 20f); p.quadTo(4.5f, 14f, 12f, 14f); p.quadTo(19.5f, 14f, 19.5f, 20f); c.drawPath(p, paint) }
            "shield" -> { poly(c, 12f, 3f, 20f, 6f, 19f, 14f, 12f, 21f, 5f, 14f, 4f, 6f, 12f, 3f); poly(c, 8.5f, 12f, 11f, 14.5f, 15.8f, 9.5f) }
            "play" -> fill(c) { poly(c, 8f, 5f, 19f, 12f, 8f, 19f) }
            "copy" -> { rrect(c, 8f, 8f, 20f, 20f, 3f); poly(c, 16f, 8f, 16f, 6f, 22f, 6f); rrect(c, 4f, 4f, 16f, 16f, 3f) }
            "share" -> { circ(c, 18f, 5f, 2.3f); circ(c, 6f, 12f, 2.3f); circ(c, 18f, 19f, 2.3f); ln(c, 8f, 11f, 16f, 6.5f); ln(c, 8f, 13f, 16f, 17.5f) }
            "refresh" -> { val p = Path(); p.addArc(RectF(4f, 4f, 20f, 20f), -50f, 290f); c.drawPath(p, paint); poly(c, 17.5f, 3.5f, 20f, 8f, 15.5f, 8.5f) }
            "thumbUp" -> { val p = Path(); p.moveTo(4f, 10f); p.lineTo(8f, 10f); p.lineTo(8f, 20f); p.lineTo(4f, 20f); p.close(); c.drawPath(p, paint); p.reset(); p.moveTo(8f, 11f); p.lineTo(11f, 4f); p.quadTo(12.5f, 3.5f, 13f, 5f); p.lineTo(13f, 9.5f); p.lineTo(18.5f, 9.5f); p.quadTo(20.5f, 9.8f, 20f, 12f); p.lineTo(18.5f, 18.5f); p.quadTo(18f, 20f, 16f, 20f); p.lineTo(8f, 20f); c.drawPath(p, paint) }
            "thumbDown" -> { val p = Path(); p.moveTo(4f, 4f); p.lineTo(8f, 4f); p.lineTo(8f, 14f); p.lineTo(4f, 14f); p.close(); c.drawPath(p, paint); p.reset(); p.moveTo(8f, 13f); p.lineTo(11f, 20f); p.quadTo(12.5f, 20.5f, 13f, 19f); p.lineTo(13f, 14.5f); p.lineTo(18.5f, 14.5f); p.quadTo(20.5f, 14.2f, 20f, 12f); p.lineTo(18.5f, 5.5f); p.quadTo(18f, 4f, 16f, 4f); p.lineTo(8f, 4f); c.drawPath(p, paint) }
            "volume" -> { poly(c, 4f, 9f, 8f, 9f, 12f, 5f, 12f, 19f, 8f, 15f, 4f, 15f, 4f, 9f); poly(c, 15f, 8.5f, 17.5f, 12f, 15f, 15.5f); poly(c, 18f, 6f, 21.5f, 12f, 18f, 18f) }
            "globe" -> { circ(c, 12f, 12f, 8.5f); val p = Path(); p.addOval(RectF(7f, 3.5f, 17f, 20.5f), Path.Direction.CW); c.drawPath(p, paint); ln(c, 3.5f, 12f, 20.5f, 12f) }
            "lock" -> { rrect(c, 5f, 10f, 19f, 20f, 3f); val p = Path(); p.addArc(RectF(8f, 3.5f, 16f, 12f), 180f, 180f); c.drawPath(p, paint); circ(c, 12f, 15f, 1.2f, true) }
            "trash" -> { ln(c, 4f, 7f, 20f, 7f); poly(c, 9f, 7f, 9.5f, 4.5f, 14.5f, 4.5f, 15f, 7f); poly(c, 6.5f, 7f, 7.5f, 20f, 16.5f, 20f, 17.5f, 7f); ln(c, 10f, 11f, 10f, 16f); ln(c, 14f, 11f, 14f, 16f) }
            "wallet" -> { rrect(c, 3f, 6f, 21f, 19f, 4f); poly(c, 3f, 9f, 21f, 9f); ln(c, 16f, 14f, 18f, 14f) }
            "bag" -> { rrect(c, 5f, 8f, 19f, 21f, 3f); val p = Path(); p.addArc(RectF(8f, 4f, 16f, 13f), 180f, 180f); c.drawPath(p, paint) }
            "archive" -> { rrect(c, 3f, 4f, 21f, 8f, 2f); rrect(c, 5f, 8f, 19f, 20f, 2f); ln(c, 9f, 12f, 15f, 12f) }
            "device" -> { rrect(c, 3f, 4f, 21f, 16f, 3f); ln(c, 8f, 20f, 16f, 20f); ln(c, 12f, 16f, 12f, 20f) }
            "help" -> { circ(c, 12f, 12f, 8.5f); poly(c, 9f, 9f, 10f, 6.5f, 13f, 6.5f, 14.5f, 8.5f, 13.5f, 10.5f, 12f, 11.8f, 12f, 14f); circ(c, 12f, 17f, 1f, true) }
            "info" -> { circ(c, 12f, 12f, 8.5f); ln(c, 12f, 11f, 12f, 17f); circ(c, 12f, 7.8f, 1.1f, true) }
            "moon" -> { val p = Path(); p.moveTo(15f, 3f); p.quadTo(7f, 4f, 6f, 12f); p.quadTo(6f, 20f, 14f, 21f); p.quadTo(10f, 17f, 11f, 12f); p.quadTo(12f, 7f, 15f, 3f); c.drawPath(p, paint) }
            "sun" -> { circ(c, 12f, 12f, 4f); for (i in 0 until 8) { val a = Math.PI * i / 4.0; ln(c, (12 + 6.2 * Math.cos(a)).toFloat(), (12 + 6.2 * Math.sin(a)).toFloat(), (12 + 8.5 * Math.cos(a)).toFloat(), (12 + 8.5 * Math.sin(a)).toFloat()) } }
            "font" -> { poly(c, 5f, 19f, 12f, 5f, 19f, 19f); ln(c, 8f, 14f, 16f, 14f) }
            "palette" -> { circ(c, 12f, 12f, 9f); circ(c, 8f, 9f, 1.2f, true); circ(c, 12f, 7f, 1.2f, true); circ(c, 16f, 10f, 1.2f, true); circ(c, 14f, 16f, 1.2f, true) }
            "target" -> { circ(c, 12f, 12f, 8.5f); circ(c, 12f, 12f, 4.5f); circ(c, 12f, 12f, 1.2f, true); ln(c, 12f, 1.5f, 12f, 5f); ln(c, 12f, 19f, 12f, 22.5f); ln(c, 1.5f, 12f, 5f, 12f); ln(c, 19f, 12f, 22.5f, 12f) }
            "plug" -> { poly(c, 8f, 3f, 8f, 9f); poly(c, 16f, 3f, 16f, 9f); rrect(c, 6f, 9f, 18f, 15f, 2f); ln(c, 12f, 15f, 12f, 21f) }
            "key" -> { circ(c, 7.5f, 12f, 4f); poly(c, 11.5f, 12f, 21f, 12f); ln(c, 17f, 12f, 17f, 15.5f); ln(c, 20f, 12f, 20f, 15f) }
            "cloud" -> { val p = Path(); p.moveTo(7f, 18f); p.quadTo(3f, 18f, 3f, 14.5f); p.quadTo(3f, 11.5f, 6.5f, 11f); p.quadTo(7f, 6f, 12f, 6f); p.quadTo(16.5f, 6f, 17.5f, 10.5f); p.quadTo(21f, 10.5f, 21f, 14.2f); p.quadTo(21f, 18f, 17.5f, 18f); p.close(); c.drawPath(p, paint) }
            "phone" -> { val p = Path(); p.moveTo(7f, 3f); p.lineTo(10f, 3f); p.lineTo(11.5f, 7.5f); p.lineTo(9f, 9.5f); p.quadTo(10.5f, 13.5f, 14.5f, 15f); p.lineTo(16.5f, 12.5f); p.lineTo(21f, 14f); p.lineTo(21f, 17f); p.quadTo(21f, 20f, 18f, 20f); p.quadTo(7f, 19f, 3.5f, 8f); p.quadTo(3f, 4f, 7f, 3f); p.close(); c.drawPath(p, paint) }
            "mic" -> { rrect(c, 9f, 3f, 15f, 13f, 3f); val p = Path(); p.addArc(RectF(6f, 7f, 18f, 18f), 0f, 180f); c.drawPath(p, paint); ln(c, 12f, 18f, 12f, 21f); ln(c, 8.5f, 21f, 15.5f, 21f) }
            "camera" -> { rrect(c, 3f, 7f, 21f, 20f, 4f); poly(c, 8f, 7f, 9.5f, 4.5f, 14.5f, 4.5f, 16f, 7f); circ(c, 12f, 13.5f, 3.5f) }
            "stop" -> fill(c) { rrect(c, 7f, 7f, 17f, 17f, 2.5f) }
            "download" -> { ln(c, 12f, 3f, 12f, 15f); poly(c, 7.5f, 11f, 12f, 15.5f, 16.5f, 11f); poly(c, 4f, 18f, 4f, 21f, 20f, 21f, 20f, 18f) }
            "history" -> { val p = Path(); p.addArc(RectF(4f, 4f, 20f, 20f), 40f, 285f); c.drawPath(p, paint); poly(c, 3.5f, 7f, 4.5f, 11.5f, 9f, 10f); poly(c, 12f, 7.5f, 12f, 12f, 15.5f, 14f) }
            "home" -> { poly(c, 3f, 11f, 12f, 3f, 21f, 11f); poly(c, 5.5f, 9f, 5.5f, 20f, 18.5f, 20f, 18.5f, 9f); rrect(c, 10f, 14f, 14f, 20f, 1.5f) }
            "star" -> poly(c, 12f, 3f, 14.8f, 9.2f, 21.5f, 10f, 16.5f, 14.7f, 18f, 21.2f, 12f, 17.8f, 6f, 21.2f, 7.5f, 14.7f, 2.5f, 10f, 9.2f, 9.2f, 12f, 3f)
            "file" -> { poly(c, 6f, 3f, 14f, 3f, 19f, 8f, 19f, 21f, 6f, 21f, 6f, 3f); poly(c, 14f, 3f, 14f, 8f, 19f, 8f); ln(c, 9f, 13f, 16f, 13f); ln(c, 9f, 17f, 14f, 17f) }
            "scan" -> { poly(c, 4f, 9f, 4f, 4f, 9f, 4f); poly(c, 15f, 4f, 20f, 4f, 20f, 9f); poly(c, 20f, 15f, 20f, 20f, 15f, 20f); poly(c, 9f, 20f, 4f, 20f, 4f, 15f); ln(c, 4f, 12f, 20f, 12f) }
            "arrowUp" -> { ln(c, 12f, 20f, 12f, 4f); poly(c, 5.5f, 10.5f, 12f, 4f, 18.5f, 10.5f) }
            "send" -> { poly(c, 3f, 11f, 21f, 3f, 14f, 21f, 11f, 13f, 3f, 11f) }
            else -> { circ(c, 12f, 12f, 8f); ln(c, 8f, 12f, 16f, 12f) }
        }
    }
}
