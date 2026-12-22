package app.jithub.android

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

class MonthlyActivity : Activity() {
    lateinit var pal: Palette
    lateinit var w: Widgets
    var sel = 0
    lateinit var col: LinearLayout
    lateinit var chipRow: LinearLayout
    lateinit var scroll: ScrollView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pal = palette(Store(this).isDark())
        w = Widgets(this, pal)
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.bg
        try { Repo.load(this) } catch (_: Exception) {}
        sel = if (Repo.issues.isNotEmpty()) 0 else -1

        val root = Ui.vbox(this)
        root.setBackgroundColor(pal.bg)
        root.addView(w.backHeader("每月精选", { finish() }))
        scroll = ScrollView(this)
        scroll.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        scroll.isFillViewport = true
        scroll.overScrollMode = View.OVER_SCROLL_NEVER
        col = Ui.vbox(this)
        col.setPadding(dp(14), dp(4), dp(14), dp(28))
        col.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        scroll.addView(col)
        root.addView(scroll)
        setContentView(root)
        build()
    }

    fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

    fun build() {
        col.removeAllViews()
        col.addView(Ui.label(this, "HelloGitHub 月刊", 21f, pal.text, true))
        val sub = Ui.label(this, "每月挑选有趣、实用的开源项目 · 共 ${Repo.issues.size} 期", 13f, pal.text2)
        sub.setPadding(0, dp(4), 0, dp(10))
        col.addView(sub)
        if (Repo.issues.isEmpty()) {
            col.addView(Ui.card(this, pal).apply { addView(Ui.label(this@MonthlyActivity, "没有加载到月刊数据。", 14f, pal.text2)) })
            return
        }
        // 期号 chips
        val hs = HorizontalScrollView(this)
        hs.isHorizontalScrollBarEnabled = false
        chipRow = Ui.hbox(this)
        for ((i, issue) in Repo.issues.withIndex()) {
            val active = i == sel
            val c = Ui.button(this, "第 ${issue.number} 期 · ${issue.projects.size}", 12.5f, if (active) Color.WHITE else pal.text2, if (active) pal.accent else pal.card, 16f, 12, 7, active, if (active) 0 else pal.border)
            c.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8) }
            c.setOnClickListener {
                sel = i
                scroll.post { scroll.scrollTo(0, 0) }
                build()
            }
            chipRow.addView(c)
        }
        hs.addView(chipRow)
        col.addView(hs)
        col.addView(Ui.spacer(this, 12))

        val issue = Repo.issues[sel.coerceIn(0, Repo.issues.size - 1)]
        val head = Ui.hbox(this)
        head.gravity = Gravity.CENTER_VERTICAL
        val ht = Ui.label(this, "《HelloGitHub》第 ${issue.number} 期", 18f, pal.text, true)
        ht.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        head.addView(ht)
        val open = Ui.button(this, "在浏览器打开月刊 ↗", 12.5f, pal.accent, pal.accentSoft, 10f, 12, 7)
        open.setOnClickListener {
            Net.openExternal(this, "https://github.com/521xueweihan/HelloGitHub/blob/master/content/HelloGitHub${issue.number}.md")
        }
        head.addView(open)
        col.addView(head)
        col.addView(Ui.spacer(this, 10))

        for ((i, p) in issue.projects.withIndex()) {
            val card = Ui.vbox(this)
            card.setPadding(dp(13), dp(12), dp(13), dp(12))
            card.background = Ui.rounded(this, pal.card, 14f, pal.border, 1f)
            card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(9) }
            val top = Ui.hbox(this)
            top.gravity = Gravity.TOP
            val num = Ui.label(this, "${i + 1}", 13f, pal.muted, true)
            num.layoutParams = LinearLayout.LayoutParams(dp(22), ViewGroup.LayoutParams.WRAP_CONTENT)
            num.setPadding(0, dp(9), 0, 0)
            top.addView(num)
            val inCat = Repo.find(p.repo)
            if (inCat != null) top.addView(w.appIcon(inCat.fullName, inCat.title, 40)) else top.addView(letterIcon(p.repo.substringAfter('/'), 40))
            top.addView(Ui.hspace(this, 10))
            val c = Ui.vbox(this)
            c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            val titleText = when {
                inCat != null -> inCat.title
                else -> p.repo.substringAfter('/')
            }
            val titleRow = Ui.hbox(this)
            titleRow.gravity = Gravity.CENTER_VERTICAL
            val tt = Ui.label(this, titleText, 14.5f, pal.text, true)
            tt.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(6) }
            titleRow.addView(tt)
            if (p.category.isNotEmpty()) titleRow.addView(Ui.pill(this, p.category, pal.accent, pal.accentSoft, 10.5f))
            c.addView(titleRow)
            c.addView(Ui.label(this, p.repo, 11.5f, pal.muted))
            val s = Ui.label(this, p.summary, 12.5f, pal.text2)
            s.setPadding(0, dp(4), 0, 0)
            s.maxLines = 4
            c.addView(s)
            top.addView(c)
            card.addView(top)
            val btns = Ui.hbox(this)
            btns.setPadding(0, dp(9), 0, 0)
            btns.gravity = Gravity.END
            if (inCat != null) {
                val b = Ui.button(this, "查看详情", 12.5f, pal.accent, pal.accentSoft, 9f, 14, 7)
                b.setOnClickListener { startActivity(android.content.Intent(this, DetailActivity::class.java).putExtra("fullName", inCat.fullName)) }
                btns.addView(b)
                btns.addView(Ui.hspace(this, 8))
            }
            val g = Ui.button(this, "GitHub ↗", 12.5f, pal.text2, pal.card2, 9f, 13, 7, true, pal.border)
            g.setOnClickListener { Net.openExternal(this, "https://github.com/${p.repo}") }
            btns.addView(g)
            card.addView(btns)
            col.addView(card)
        }
    }

    fun letterIcon(name: String, sizeDp: Int): View {
        val fm = FrameLayout(this)
        fm.layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        val colors = listOf(0xFF2F6BFF.toInt(), 0xFF7C3AED.toInt(), 0xFF0EA5E9.toInt(), 0xFF10B981.toInt(), 0xFFF59E0B.toInt(), 0xFFEF4444.toInt(), 0xFFEC4899.toInt())
        val c = colors[(name.hashCode() and 0x7fffffff) % colors.size]
        fm.background = Ui.rounded(this, c, sizeDp * 0.26f)
        val tv = Ui.label(this, name.take(1).uppercase(), sizeDp * 0.42f, Color.WHITE, true)
        tv.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER)
        fm.addView(tv)
        return fm
    }
}