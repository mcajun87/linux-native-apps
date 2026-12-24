package com.deepseek.harness

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.View

/** 轻量自绘图标，避免用 emoji/字符充当功能图标。 */
class GlyphView(ctx: Context, private val name: String, private val tint: Int, private val box: Int = 0) : View(ctx) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val d = resources.displayMetrics.density

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        if (box != 0) { p.style = Paint.Style.FILL; p.color = box; if (name == "plus") canvas.drawCircle(w / 2f, h / 2f, w / 2f, p) else canvas.drawRoundRect(RectF(0f, 0f, w, h), w * 0.28f, w * 0.28f, p) }
        val l = if (box != 0) w * 0.28f else w * 0.10f; val t = if (box != 0) h * 0.28f else h * 0.10f
        val r = w - l; val b = h - t; val iw = r - l; val ih = b - t
        p.color = tint; p.style = Paint.Style.STROKE; p.strokeWidth = 1.9f * d; p.strokeCap = Paint.Cap.ROUND; p.strokeJoin = Paint.Join.ROUND
        when (name) {
            "plus" -> { canvas.drawLine(l + iw * .5f, t, l + iw * .5f, b, p); canvas.drawLine(l, t + ih * .5f, r, t + ih * .5f, p) }
            "close" -> { canvas.drawLine(l + iw * .2f, t + ih * .2f, r - iw * .2f, b - ih * .2f, p); canvas.drawLine(r - iw * .2f, t + ih * .2f, l + iw * .2f, b - ih * .2f, p) }
            "check" -> { val path = Path(); path.moveTo(l + iw * .15f, t + ih * .55f); path.lineTo(l + iw * .42f, b - ih * .2f); path.lineTo(r - iw * .12f, t + ih * .2f); canvas.drawPath(path, p) }
            "back" -> { val path = Path(); path.moveTo(l + iw * .6f, t + ih * .1f); path.lineTo(l + iw * .15f, t + ih * .5f); path.lineTo(l + iw * .6f, b - ih * .1f); canvas.drawPath(path, p) }
            "stop" -> { p.style = Paint.Style.FILL; canvas.drawRoundRect(RectF(l + iw * .22f, t + ih * .22f, r - iw * .22f, b - ih * .22f), iw * .12f, iw * .12f, p) }
            "send" -> { canvas.drawLine(l + iw * .5f, b, l + iw * .5f, t, p); val path = Path(); path.moveTo(l + iw * .2f, t + ih * .32f); path.lineTo(l + iw * .5f, t); path.lineTo(r - iw * .2f, t + ih * .32f); canvas.drawPath(path, p) }
            "mic" -> {
                canvas.drawRoundRect(RectF(l + iw * .3f, t, r - iw * .3f, t + ih * .55f), iw * .2f, iw * .2f, p)
                canvas.drawArc(RectF(l + iw * .16f, t + ih * .18f, r - iw * .16f, t + ih * .82f), 0f, 180f, false, p)
                canvas.drawLine(l + iw * .5f, t + ih * .74f, l + iw * .5f, b, p); canvas.drawLine(l + iw * .28f, b, r - iw * .28f, b, p)
            }
            "voice" -> {
                val cx = l + iw * .5f; val cy = t + ih * .5f
                p.style = Paint.Style.FILL; canvas.drawCircle(cx, cy, iw * .085f, p); p.style = Paint.Style.STROKE
                canvas.drawArc(RectF(cx - iw * .20f, cy - ih * .22f, cx + iw * .28f, cy + ih * .22f), -52f, 104f, false, p)
                canvas.drawArc(RectF(cx - iw * .28f, cy + ih * .22f, cx + iw * .20f, cy - ih * .22f), 128f, 104f, false, p)
                canvas.drawArc(RectF(cx - iw * .32f, cy - ih * .40f, cx + iw * .46f, cy + ih * .40f), -48f, 96f, false, p)
                canvas.drawArc(RectF(cx - iw * .46f, cy + ih * .40f, cx + iw * .32f, cy - ih * .40f), 132f, 96f, false, p)
            }
            "camera" -> {
                canvas.drawRoundRect(RectF(l + iw * .02f, t + ih * .22f, r - iw * .02f, b - ih * .10f), iw * .18f, iw * .18f, p)
                val path = Path(); path.moveTo(l + iw * .24f, t + ih * .22f); path.lineTo(l + iw * .34f, t + ih * .08f); path.lineTo(l + iw * .66f, t + ih * .08f); path.lineTo(l + iw * .76f, t + ih * .22f); canvas.drawPath(path, p)
                canvas.drawCircle(l + iw * .5f, t + ih * .58f, iw * .20f, p)
            }
            "image" -> {
                canvas.drawRoundRect(RectF(l, t + ih * .08f, r, b - ih * .08f), iw * .14f, iw * .14f, p)
                p.style = Paint.Style.FILL; canvas.drawCircle(l + iw * .28f, t + ih * .34f, iw * .07f, p); p.style = Paint.Style.STROKE
                val path = Path(); path.moveTo(l + iw * .08f, b - ih * .2f); path.lineTo(l + iw * .38f, t + ih * .5f); path.lineTo(l + iw * .58f, t + ih * .72f); path.lineTo(l + iw * .74f, t + ih * .54f); path.lineTo(r - iw * .06f, b - ih * .24f); canvas.drawPath(path, p)
            }
            "private" -> {
                val brim = Path(); brim.moveTo(l + iw * .04f, t + ih * .46f); brim.quadTo(l + iw * .5f, t + ih * .56f, r - iw * .04f, t + ih * .46f); canvas.drawPath(brim, p)
                val crown = Path(); crown.moveTo(l + iw * .26f, t + ih * .46f); crown.lineTo(l + iw * .32f, t + ih * .12f); crown.lineTo(r - iw * .32f, t + ih * .12f); crown.lineTo(r - iw * .26f, t + ih * .46f); canvas.drawPath(crown, p)
                canvas.drawCircle(l + iw * .32f, t + ih * .72f, iw * .14f, p); canvas.drawCircle(r - iw * .32f, t + ih * .72f, iw * .14f, p)
                canvas.drawLine(l + iw * .46f, t + ih * .72f, r - iw * .46f, t + ih * .72f, p)
            }
            "speaker" -> {
                val path = Path(); path.moveTo(l + iw * .08f, t + ih * .38f); path.lineTo(l + iw * .32f, t + ih * .38f); path.lineTo(l + iw * .58f, t + ih * .14f); path.lineTo(l + iw * .58f, b - ih * .14f); path.lineTo(l + iw * .32f, t + ih * .62f); path.lineTo(l + iw * .08f, t + ih * .62f); path.close(); canvas.drawPath(path, p)
                canvas.drawArc(RectF(l + iw * .42f, t + ih * .26f, r - iw * .04f, b - ih * .26f), -45f, 90f, false, p)
                canvas.drawArc(RectF(l + iw * .28f, t + ih * .1f, r + iw * .1f, b - ih * .1f), -42f, 84f, false, p)
            }
            "shuffle" -> {
                val a = Path(); a.moveTo(l, t + ih * .26f); a.lineTo(l + iw * .3f, t + ih * .26f); a.lineTo(l + iw * .68f, b - ih * .26f); a.lineTo(r, b - ih * .26f); canvas.drawPath(a, p)
                val b1 = Path(); b1.moveTo(l, b - ih * .26f); b1.lineTo(l + iw * .3f, b - ih * .26f); b1.lineTo(l + iw * .52f, t + ih * .52f); canvas.drawPath(b1, p)
                val c = Path(); c.moveTo(r - iw * .16f, t + ih * .08f); c.lineTo(r, t + ih * .26f); c.lineTo(r - iw * .16f, t + ih * .44f); canvas.drawPath(c, p)
                val c2 = Path(); c2.moveTo(r - iw * .16f, b - ih * .44f); c2.lineTo(r, b - ih * .26f); c2.lineTo(r - iw * .16f, b - ih * .08f); canvas.drawPath(c2, p)
                val c3 = Path(); c3.moveTo(l + iw * .52f, t + ih * .26f); c3.lineTo(l + iw * .66f, t + ih * .26f); c3.lineTo(l + iw * .78f, t + ih * .4f); canvas.drawPath(c3, p)
            }
            "sparkle" -> {
                val path = Path(); val cx = l + iw * .5f; val cy = t + ih * .5f
                path.moveTo(cx, t); path.quadTo(cx + iw * .08f, cy - ih * .08f, r, cy); path.quadTo(cx + iw * .08f, cy + ih * .08f, cx, b); path.quadTo(cx - iw * .08f, cy + ih * .08f, l, cy); path.quadTo(cx - iw * .08f, cy - ih * .08f, cx, t); path.close(); canvas.drawPath(path, p)
            }
            "pin" -> {
                canvas.drawCircle(l + iw * .5f, t + ih * .38f, iw * .2f, p)
                canvas.drawLine(l + iw * .5f, t + ih * .58f, l + iw * .5f, b, p)
                canvas.drawLine(l + iw * .3f, t + ih * .14f, l + iw * .7f, t + ih * .14f, p)
            }
            "search" -> { canvas.drawCircle(l + iw * .44f, t + ih * .44f, iw * .3f, p); canvas.drawLine(l + iw * .66f, t + ih * .66f, r, b, p) }
            "folder" -> {
                val path = Path(); path.moveTo(l, t + ih * .24f); path.lineTo(l + iw * .4f, t + ih * .24f); path.lineTo(l + iw * .5f, t + ih * .36f); path.lineTo(r, t + ih * .36f); path.lineTo(r, b); path.lineTo(l, b); path.close(); canvas.drawPath(path, p)
            }
            "memory" -> {
                canvas.drawRoundRect(RectF(l + iw * .14f, t + ih * .18f, r - iw * .14f, b - ih * .18f), iw * .18f, iw * .18f, p)
                canvas.drawCircle(l + iw * .5f, t + ih * .5f, iw * .11f, p)
                for (i in 0..2) { val x = l + iw * (.28f + .22f * i); canvas.drawLine(x, t + ih * .02f, x, t + ih * .18f, p); canvas.drawLine(x, b - ih * .18f, x, b - ih * .02f, p) }
            }
            "settings" -> {
                canvas.drawCircle(l + iw * .5f, t + ih * .5f, iw * .2f, p); canvas.drawCircle(l + iw * .5f, t + ih * .5f, iw * .36f, p)
                for (i in 0 until 8) { val a = Math.toRadians(i * 45.0); val sx = (l + iw * .5f + Math.cos(a).toFloat() * iw * .36f); val sy = (t + ih * .5f + Math.sin(a).toFloat() * ih * .36f); val ex = (l + iw * .5f + Math.cos(a).toFloat() * iw * .46f); val ey = (t + ih * .5f + Math.sin(a).toFloat() * ih * .46f); canvas.drawLine(sx, sy, ex, ey, p) }
            }
            "shield" -> { val sp = Path(); sp.moveTo(l + iw * .5f, t + ih * .06f); sp.lineTo(r - iw * .12f, t + ih * .2f); sp.lineTo(r - iw * .18f, t + ih * .6f); sp.quadTo(l + iw * .5f, b - ih * .02f, l + iw * .18f, t + ih * .6f); sp.lineTo(l + iw * .12f, t + ih * .2f); sp.close(); canvas.drawPath(sp, p); canvas.drawLine(l + iw * .33f, t + ih * .48f, l + iw * .47f, t + ih * .63f, p); canvas.drawLine(l + iw * .47f, t + ih * .63f, l + iw * .68f, t + ih * .36f, p) }
            "chevron" -> { val path = Path(); path.moveTo(l + iw * .2f, t + ih * .25f); path.lineTo(r - iw * .2f, t + ih * .5f); path.lineTo(l + iw * .2f, b - ih * .25f); canvas.drawPath(path, p) }
            "chevronDown" -> { val path = Path(); path.moveTo(l + iw * .1f, t + ih * .32f); path.lineTo(l + iw * .5f, t + ih * .66f); path.lineTo(r - iw * .1f, t + ih * .32f); canvas.drawPath(path, p) }
            "menu" -> { for (i in 0..2) { val y = t + ih * (.22f + .28f * i); canvas.drawLine(l + iw * .08f, y, r - iw * .08f, y, p) } }
            "more" -> { p.style = Paint.Style.FILL; for (i in 0..2) canvas.drawCircle(l + iw * .5f, t + ih * (.18f + .32f * i), 1.9f * d, p); p.style = Paint.Style.STROKE }
            "chat" -> { val path = Path(); path.addRoundRect(RectF(l + iw * .06f, t + ih * .12f, r - iw * .06f, b - ih * .26f), iw * .22f, iw * .22f, Path.Direction.CW); canvas.drawPath(path, p); canvas.drawLine(l + iw * .24f, b - ih * .26f, l + iw * .16f, b - ih * .04f, p); canvas.drawLine(l + iw * .16f, b - ih * .04f, l + iw * .42f, b - ih * .26f, p) }
            "grid" -> { for (i in 0..1) for (j in 0..1) { val x = l + iw * (.08f + .52f * i); val y = t + ih * (.08f + .52f * j); canvas.drawRoundRect(RectF(x, y, x + iw * .32f, y + ih * .32f), iw * .09f, iw * .09f, p) } }
            "clock" -> { canvas.drawCircle(l + iw * .5f, t + ih * .5f, iw * .4f, p); canvas.drawLine(l + iw * .5f, t + ih * .5f, l + iw * .5f, t + ih * .26f, p); canvas.drawLine(l + iw * .5f, t + ih * .5f, l + iw * .68f, t + ih * .6f, p) }
            "chart" -> { canvas.drawLine(l + iw * .1f, b, r - iw * .1f, b, p); for (i in 0..2) { val x = l + iw * (.24f + .26f * i); val hh = ih * (.3f + .2f * i); canvas.drawRoundRect(RectF(x - iw * .06f, b - hh, x + iw * .06f, b), iw * .04f, iw * .04f, p) } }
            "gauge" -> { canvas.drawArc(RectF(l + iw * .04f, t + ih * .12f, r - iw * .04f, b - ih * .04f), 150f, 240f, false, p); canvas.drawLine(l + iw * .5f, t + ih * .58f, l + iw * .70f, t + ih * .34f, p); canvas.drawCircle(l + iw * .5f, t + ih * .58f, iw * .07f, p) }
            "database" -> { val top = RectF(l + iw * .1f, t + ih * .08f, r - iw * .1f, t + ih * .32f); canvas.drawOval(top, p); canvas.drawLine(top.left, top.centerY(), top.left, b - ih * .2f, p); canvas.drawLine(top.right, top.centerY(), top.right, b - ih * .2f, p); canvas.drawArc(RectF(top.left, b - ih * .32f, top.right, b - ih * .08f), 0f, 180f, false, p); canvas.drawArc(RectF(top.left, t + ih * .3f, top.right, t + ih * .54f), 0f, 180f, false, p) }
            "wand" -> {
                canvas.drawLine(l + iw * .1f, b - ih * .08f, r - iw * .16f, t + ih * .16f, p)
                val sx = l + iw * .3f; val sy = t + ih * .22f; val sp = Path(); sp.moveTo(sx, sy - ih * .15f); sp.quadTo(sx, sy, sx + iw * .15f, sy); sp.quadTo(sx, sy, sx, sy + ih * .15f); sp.quadTo(sx, sy, sx - iw * .15f, sy); sp.quadTo(sx, sy, sx, sy - ih * .15f); canvas.drawPath(sp, p)
                p.style = Paint.Style.FILL; canvas.drawCircle(r - iw * .16f, t + ih * .24f, iw * .055f, p); canvas.drawCircle(l + iw * .2f, t + ih * .64f, iw * .045f, p); p.style = Paint.Style.STROKE
            }
            "code" -> { val a = Path(); a.moveTo(l + iw * .32f, t + ih * .22f); a.lineTo(l + iw * .08f, t + ih * .5f); a.lineTo(l + iw * .32f, b - ih * .22f); canvas.drawPath(a, p); val b1 = Path(); b1.moveTo(r - iw * .32f, t + ih * .22f); b1.lineTo(r - iw * .08f, t + ih * .5f); b1.lineTo(r - iw * .32f, b - ih * .22f); canvas.drawPath(b1, p); canvas.drawLine(l + iw * .56f, t + ih * .14f, l + iw * .44f, b - ih * .14f, p) }
            "edit" -> { canvas.drawLine(l + iw * .12f, b - ih * .12f, l + iw * .2f, b - ih * .38f, p); canvas.drawLine(l + iw * .2f, b - ih * .38f, r - iw * .22f, t + ih * .14f, p); canvas.drawLine(r - iw * .22f, t + ih * .14f, r - iw * .08f, t + ih * .28f, p); canvas.drawLine(r - iw * .08f, t + ih * .28f, l + iw * .38f, b - ih * .24f, p); canvas.drawLine(l + iw * .12f, b - ih * .12f, r - iw * .08f, b - ih * .12f, p) }
            "star" -> { val path = Path(); val cx = l + iw * .5f; val cy = t + ih * .52f; for (i in 0 until 10) { val ang = Math.toRadians((-90 + i * 36).toDouble()); val rad = if (i % 2 == 0) iw * .42f else iw * .19f; val x = cx + Math.cos(ang).toFloat() * rad; val y = cy + Math.sin(ang).toFloat() * rad; if (i == 0) path.moveTo(x, y) else path.lineTo(x, y) }; path.close(); canvas.drawPath(path, p) }
            else -> { canvas.drawCircle(l + iw * .5f, t + ih * .5f, iw * .34f, p) }
        }
    }
}
