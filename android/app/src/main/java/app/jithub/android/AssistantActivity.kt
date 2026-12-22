package app.jithub.android

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject

class AssistantActivity : Activity() {
    lateinit var store: Store
    lateinit var pal: Palette
    lateinit var w: Widgets
    lateinit var msgCol: LinearLayout
    lateinit var scroll: ScrollView
    lateinit var input: EditText
    lateinit var sendBtn: TextView
    var busy = false

    data class Msg(val text: String, val user: Boolean, val apps: List<String> = emptyList())

    val messages = ArrayList<Msg>()
    val main = Handler(Looper.getMainLooper())

    val quickQuestions = listOf("找一款录屏软件", "远程协助", "好用的下载工具", "本地笔记与知识库", "看漫画和电子书的", "管理密码")

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = Store(this)
        pal = palette(store.isDark())
        w = Widgets(this, pal)
        window.statusBarColor = pal.bg
        window.navigationBarColor = pal.bg
        try { Repo.load(this) } catch (_: Exception) {}

        val root = Ui.vbox(this)
        root.setBackgroundColor(pal.bg)
        val online = store.aiKey.isNotEmpty()
        val status = Ui.pill(this, if (online) "在线模型 · ${store.aiModel}" else "内置本地助手", if (online) pal.green else pal.accent, if (online) mix(pal.card, pal.green, 0.16f) else pal.accentSoft, 11.5f)
        root.addView(w.backHeader("AI 助手", { finish() }, status))

        scroll = ScrollView(this)
        scroll.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        scroll.isFillViewport = true
        scroll.overScrollMode = View.OVER_SCROLL_NEVER
        msgCol = Ui.vbox(this)
        msgCol.setPadding(dp(14), dp(6), dp(14), dp(14))
        msgCol.layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        scroll.addView(msgCol)
        root.addView(scroll)

        // ---- 输入栏 ----
        val bar = Ui.hbox(this)
        bar.setPadding(dp(12), dp(8), dp(12), dp(10))
        bar.setBackgroundColor(pal.card)
        bar.gravity = Gravity.BOTTOM
        input = EditText(this)
        input.hint = if (online) "描述你的需求，或直接问某款软件…" else "描述你的需求，例如：帮我找个下载工具"
        input.setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 14.5f)
        input.setTextColor(pal.text)
        input.setHintTextColor(pal.muted)
        input.background = Ui.rounded(this, pal.card2, 13f, pal.border, 1f)
        input.setPadding(dp(14), dp(10), dp(14), dp(10))
        input.maxLines = 4
        input.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        bar.addView(input)
        bar.addView(Ui.hspace(this, 8))
        sendBtn = Ui.button(this, "发送", 14f, Color.WHITE, pal.accent, 13f, 16, 11)
        sendBtn.gravity = Gravity.CENTER
        sendBtn.setOnClickListener { send() }
        input.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE) {
                send()
                true
            } else false
        }
        bar.addView(sendBtn)
        root.addView(bar)

        setContentView(root)
        renderAll()
    }

    fun dp(v: Int): Int = (v * resources.displayMetrics.density + 0.5f).toInt()

    fun renderAll() {
        msgCol.removeAllViews()
        if (messages.isEmpty()) {
            renderWelcome()
        } else {
            for (m in messages) msgCol.addView(msgView(m))
        }
        scroll.post { scroll.fullScroll(View.FOCUS_DOWN) }
    }

    fun renderWelcome() {
        val card = Ui.card(this, pal, 16f)
        card.setPadding(dp(16), dp(16), dp(16), dp(16))
        card.addView(Ui.label(this, "想找一款软件？直接说要做什么", 18f, pal.text, true))
        val sub = Ui.label(this, "说明用途即可，例如「我想把手机投屏到电脑」「需要一个看 PDF 的软件」。未填写 API Key 时由内置本地助手在 591 款应用目录中检索；在「我的 → 设置 → AI 助手」配置 OpenAI 兼容接口后可改用在线大模型。", 13f, pal.text2)
        sub.setPadding(0, dp(6), 0, dp(10))
        card.addView(sub)
        card.addView(Ui.label(this, "试试这些", 12.5f, pal.muted))
        card.addView(Ui.spacer(this, 6))
        val rows = listOf(quickQuestions.filterIndexed { i, _ -> i % 2 == 0 }.toMutableList(), quickQuestions.filterIndexed { i, _ -> i % 2 == 1 }.toMutableList())
        for (row in rows) {
            val r = Ui.hbox(this)
            for (q in row) {
                val c = Ui.button(this, q, 12.5f, pal.accent, pal.accentSoft, 18f, 13, 8, false)
                c.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { rightMargin = dp(8); bottomMargin = dp(8) }
                c.setOnClickListener {
                    input.setText(q)
                    send()
                }
                r.addView(c)
            }
            card.addView(r)
        }
        msgCol.addView(card)
    }

    fun msgView(m: Msg): View {
        val wrap = Ui.vbox(this)
        wrap.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(10) }
        if (m.user) {
            val row = Ui.hbox(this)
            row.gravity = Gravity.END
            val b = Ui.label(this, m.text, 14.5f, Color.WHITE)
            b.setPadding(dp(14), dp(10), dp(14), dp(10))
            b.background = Ui.rounded(this, pal.accent, 16f)
            b.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { // 最多占 86% 宽
                width = (resources.displayMetrics.widthPixels * 0.82f).toInt()
            }
            b.maxWidth = (resources.displayMetrics.widthPixels * 0.82f).toInt()
            b.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            row.addView(b)
            wrap.addView(row)
            return wrap
        }
        val b = Ui.label(this, m.text, 14.5f, pal.text)
        b.setPadding(dp(14), dp(11), dp(14), dp(11))
        b.background = Ui.rounded(this, pal.card, 16f, pal.border, 1f)
        wrap.addView(b)
        if (m.apps.isNotEmpty()) {
            wrap.addView(Ui.spacer(this, 6))
            for (full in m.apps) {
                val a = Repo.find(full) ?: continue
                val row = Ui.hbox(this)
                row.setPadding(dp(10), dp(8), dp(10), dp(8))
                row.background = Ui.rounded(this, pal.card, 13f, pal.border, 1f)
                row.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(6) }
                val ic = w.appIcon(a.fullName, a.title, 36)
                row.addView(ic)
                row.addView(Ui.hspace(this, 10))
                val c = Ui.vbox(this)
                c.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                c.addView(Ui.label(this, "${a.title} · ★ ${Repo.hot(a.stars)}", 13.5f, pal.text, true))
                val s = Ui.label(this, "${Repo.catLabel(Repo.primaryGroup(a))} · ${a.summary}", 12f, pal.muted)
                s.maxLines = 2
                c.addView(s)
                row.addView(c)
                row.addView(IconView(this, "next", pal.muted, 16f))
                row.setOnClickListener { startActivity(android.content.Intent(this, DetailActivity::class.java).putExtra("fullName", a.fullName)) }
                wrap.addView(row)
            }
        }
        return wrap
    }

    fun send() {
        if (busy) return
        val text = input.text.toString().trim()
        if (text.isEmpty()) return
        input.setText("")
        messages.add(Msg(text, true))
        renderAll()
        try {
            val imm = getSystemService(INPUT_METHOD_SERVICE) as InputMethodManager
            imm.hideSoftInputFromWindow(input.windowToken, 0)
        } catch (_: Exception) {}
        val key = store.aiKey
        if (key.isEmpty()) {
            val (reply, repos) = Repo.localAssistant(text)
            messages.add(Msg(reply, false, repos))
            renderAll()
        } else {
            busy = true
            sendBtn.text = "思考中"
            sendBtn.alpha = 0.6f
            messages.add(Msg("AI 正在思考…", false))
            renderAll()
            val history = messages.filter { it.text != "AI 正在思考…" }.takeLast(7)
            Thread {
                var reply: String? = null
                var err: String? = null
                try {
                    reply = callOnline(history)
                } catch (e: Exception) {
                    err = e.message ?: e.javaClass.simpleName
                }
                main.post {
                    busy = false
                    sendBtn.text = "发送"
                    sendBtn.alpha = 1f
                    messages.removeAt(messages.size - 1)
                    if (reply != null) {
                        val found = ArrayList<String>()
                        for (m in Regex("[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+").findAll(reply)) {
                            val a = Repo.find(m.value.trimEnd('.', ',', '，', '。'))
                            if (a != null && a.fullName !in found) found.add(a.fullName)
                        }
                        messages.add(Msg(reply.trim(), false, found.take(4)))
                    } else {
                        messages.add(Msg("AI 请求失败：$err\n\n可以到「我的 → 设置 → AI 助手」清空 API Key 改用内置本地助手，或检查 API 地址、Key 与模型名。", false))
                    }
                    renderAll()
                }
            }.start()
        }
    }

    fun callOnline(history: List<Msg>): String {
        val base = store.aiBase.trimEnd('/')
        val url = if (base.endsWith("/chat/completions")) base else "$base/chat/completions"
        val cat = StringBuilder()
        for (a in Repo.apps) {
            cat.append(a.fullName).append(" | ").append(a.title).append(" | ").append(Repo.catLabel(Repo.primaryGroup(a))).append(" | ").append(a.summary.take(70))
            if (a.dl("android") != null) cat.append(" | Android可装")
            cat.append('\n')
        }
        val system = "你是 Jithub 应用商店里的软件推荐助手。下面是可推荐的开源应用目录（每行：owner/repo | 名称 | 分类 | 简介 | 平台标记），共 ${Repo.apps.size} 款：\n" +
            cat + "\n回答要求：用简体中文，简短说明推荐理由（2-3 句），推荐 1-4 款，并且必须原样写出它们的 owner/repo（例如 rustdesk/rustdesk），应用会自动显示为可点击卡片。不要推荐目录以外的软件，不确定时直接说明。"
        val msgs = JSONArray()
        msgs.put(JSONObject().put("role", "system").put("content", system))
        for (m in history) {
            msgs.put(JSONObject().put("role", if (m.user) "user" else "assistant").put("content", m.text))
        }
        val body = JSONObject()
            .put("model", store.aiModel.ifEmpty { "gpt-4o-mini" })
            .put("temperature", 0.3)
            .put("messages", msgs)
            .toString()
        val resp = Net.postJson(url, mapOf("Authorization" to "Bearer ${store.aiKey}", "Content-Type" to "application/json"), body, 60000)
        val content = JSONObject(resp).optJSONArray("choices")?.optJSONObject(0)?.optJSONObject("message")?.optString("content")
        if (content.isNullOrEmpty()) throw RuntimeException("返回中没有 choices[0].message.content")
        return content
    }
}