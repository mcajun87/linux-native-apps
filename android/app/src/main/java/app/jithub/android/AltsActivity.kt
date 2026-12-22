package app.jithub.android

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

class AltsActivity : Activity() {
    lateinit var pal: Palette
    lateinit var w: Widgets

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pal = palette(Store(this).isDark())
        w = Widgets(this, pal)
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.bg
        try { Repo.load(this) } catch (_: Exception) {}

        val root = Ui.vbox(this)
        root.setBackgroundColor(pal.bg)
        root.addView(w.backHeader("开源替代", { finish() }))
        val sv = ScrollView(this)
        sv.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        sv.isFillViewport = true
        sv.overScrollMode = View.OVER_SCROLL_NEVER
        val col = Ui.vbox(this)
        col.setPadding(dp(14), dp(4), dp(14), dp(28))
        col.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        sv.addView(col)
        root.addView(sv)
        setContentView(root)
        build(col)
    }

    fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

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

    fun build(col: LinearLayout) {
        col.addView(Ui.label(this, "按用途找开源方案", 22f, pal.text, true))
        val sub = Ui.label(this, "共 ${Repo.topics.size} 个用途场景 · 数据来自上游 Jithub 的开源替代清单。每个场景列出可替代的商业软件与开源选项，并标注许可、语言、上手难度与迁移注意点。", 13f, pal.text2)
        sub.setPadding(0, dp(4), 0, dp(12))
        col.addView(sub)

        for (topic in Repo.topics) {
            val card = Ui.card(this, pal, 16f)
            card.setPadding(dp(14), dp(14), dp(14), dp(10))
            card.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(12) }
            card.addView(Ui.label(this, topic.title, 17.5f, pal.text, true))
            // 替代品牌 pills
            val brands = android.widget.HorizontalScrollView(this)
            brands.isHorizontalScrollBarEnabled = false
            val br = Ui.hbox(this)
            br.setPadding(0, dp(6), 0, dp(4))
            for (b in topic.brands) {
                val p = Ui.pill(this, "替代 $b", pal.red, mix(pal.card, pal.red, 0.12f), 11.5f)
                p.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(6) }
                br.addView(p)
            }
            brands.addView(br)
            card.addView(brands)

            for (opt in topic.options) {
                val inCat = Repo.find(opt.repo)
                val row = Ui.vbox(this)
                row.setPadding(dp(12), dp(11), dp(12), dp(11))
                row.background = Ui.rounded(this, pal.card2, 13f)
                row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) }
                val top = Ui.hbox(this)
                top.gravity = Gravity.CENTER_VERTICAL
                val shortName = opt.repo.substringAfter('/')
                if (inCat != null) top.addView(w.appIcon(inCat.fullName, inCat.title, 38)) else top.addView(letterIcon(shortName, 38))
                top.addView(Ui.hspace(this, 10))
                val c = Ui.vbox(this)
                c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                c.addView(Ui.label(this, inCat?.title ?: shortName, 15f, pal.text, true))
                c.addView(Ui.label(this, opt.repo, 11.5f, pal.muted))
                top.addView(c)
                row.addView(top)
                // pills
                val pr = Ui.hbox(this)
                pr.setPadding(0, dp(7), 0, 0)
                val pills = ArrayList<Pair<String, Pair<Int, Int>>>()
                if (opt.license.isNotEmpty()) pills.add(opt.license to (pal.text2 to pal.card))
                if (opt.language.isNotEmpty()) pills.add("中文：${opt.language}" to (pal.text2 to pal.card))
                if (opt.effort.isNotEmpty()) pills.add("上手：${opt.effort}" to (pal.warn to mix(pal.card, pal.warn, 0.14f)))
                for ((txt, cols) in pills) {
                    val p = Ui.pill(this, txt, cols.first, cols.second, 11f)
                    p.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(6); bottomMargin = dp(4) }
                    pr.addView(p)
                }
                row.addView(pr)
                if (opt.fit.isNotEmpty()) {
                    val f = Ui.label(this, opt.fit, 13f, pal.text2)
                    f.setPadding(0, dp(4), 0, 0)
                    row.addView(f)
                }
                if (opt.limit.isNotEmpty()) {
                    val l = Ui.label(this, "迁移提醒：${opt.limit}", 12f, pal.muted)
                    l.setPadding(0, dp(4), 0, 0)
                    row.addView(l)
                }
                val btnRow = Ui.hbox(this)
                btnRow.setPadding(0, dp(8), 0, 0)
                btnRow.gravity = Gravity.END
                if (inCat != null) {
                    val b = Ui.button(this, "查看详情", 12.5f, pal.accent, pal.accentSoft, 9f, 14, 7)
                    b.setOnClickListener { startActivity(android.content.Intent(this, DetailActivity::class.java).putExtra("fullName", inCat.fullName)) }
                    btnRow.addView(b)
                } else {
                    val b = Ui.button(this, "在 GitHub 查看 ↗", 12.5f, pal.text2, pal.card, 9f, 14, 7, true, pal.border)
                    b.setOnClickListener { Net.openExternal(this, "https://github.com/${opt.repo}") }
                    btnRow.addView(b)
                }
                row.addView(btnRow)
                card.addView(row)
            }
            col.addView(card)
        }
        if (Repo.topics.isEmpty()) {
            col.addView(Ui.card(this, pal).apply { addView(Ui.label(this@AltsActivity, "没有加载到开源替代数据。", 14f, pal.text2)) })
        }
    }
}