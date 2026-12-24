package com.deepseek.harness

import android.app.Activity
import android.Manifest
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Base64
import android.text.InputType
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.*
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.Locale
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URL
import java.security.MessageDigest
import java.security.SecureRandom
import java.net.URLEncoder
import java.util.UUID
import kotlin.concurrent.thread

class MainActivity : Activity() {
    companion object {
        const val PREFS = "dsh_native_prefs"; const val DSH_CLIENT_VERSION = "0.4.0-alpha.1"; const val ACCOUNT_PLATFORM = "https://platform.deepseek.com"; const val ACCOUNT_INFERENCE = "https://api.deepseek.com"; const val VERSION = "6.21.24"; const val TOKEN_LIMIT = 1_048_576L
        data class NativePlugin(val id: String, val name: String, val desc: String, val icon: String, val toolName: String)
        // 对齐官方仓库 packages/llm/llm-deepseek/src/models.ts 的 DEFAULT_MODELS（deepseek-flash / deepseek-v4-pro，上下文 1,048,576）
        val MODELS = listOf("deepseek-flash" to "DeepSeek-V4.1-Flash-1214", "deepseek-v4-pro" to "DeepSeek-V4-Pro")
        val NAV = listOf("插件" to "grid", "自动化任务" to "clock", "上下文洞察" to "chart", "技能中枢" to "wand", "记忆系统" to "sparkle", "更多" to "more")
        // 官方仓库 deepseek-ai/deepseek-harness 的真实组合包（packages/util/official-bundles/src/bundles.ts + 各包 locale/zh.json）
        val PLG_OFFICIAL = listOf(
            Triple("时间线", "在长程任务中替代待办工具。智能体主动维护任务树，可通过实时进度条和定时报告跟踪进展。", "@deepseek-ai/dsh-timeline"),
            Triple("Office 只读预览", "实验性原生 Office 只读预览，默认关闭，仅在 Desktop 中渲染。", "@deepseek-ai/dsh-office-frame-forwarding-bundle"),
            Triple("会话搜索", "询问以往的工作，智能体会搜索同一工作区的历史会话来回答。", "@deepseek-ai/dsh-experimental-session-search"),
            Triple("持久终端", "以侧栏标签页打开的终端，可旁观或直接键入接管，进程在多次工具调用间持续运行。", "@deepseek-ai/dsh-experimental-terminal-bundle"),
            Triple("DSH 徽章技能", "让 Agent 为文档、PR 等产出添加「powered by dsh」徽章。", "@deepseek-ai/dsh-experimental-badge-skill-bundle"),
            Triple("随对话更新的标题", "根据你的所有消息生成会话标题，并在主要任务变化时更新，而不是只根据第一条消息生成。", "@deepseek-ai/dsh-experimental-session-titles-bundle"),
            Triple("语音输入", "登录 DeepSeek 账号或配置 API Key 后使用云端识别转写录音，也可下载本地 SenseVoice 模型。", "@deepseek-ai/dsh-experimental-voice-input-bundle"),
            Triple("语音朗读", "登录 DeepSeek 账号或配置 API Key 后朗读助手回复，使用 DeepSeek 云端语音合成，按字符计费。", "@deepseek-ai/dsh-read-aloud-bundle"),
            Triple("思考过程机器翻译", "把展开的「思考」行翻译成你选择的语言，点击「查看原文」可切回原文。", "@deepseek-ai/dsh-experimental-cot-translation-bundle"),
            Triple("自动授权审查", "每次工具调用前由模型对照你的要求检查，获准的立即运行，被拒绝的等你审批。", "@deepseek-ai/dsh-experimental-auto-review"),
            Triple("开发者工具", "查看会话诊断、每轮上下文/耗时/成本、Slot 树，并在 Chrome DevTools 调试后端。", "@deepseek-ai/dsh-experimental-inspector-profile"),
            Triple("LiveShare 会话分享", "把当前会话分享给同事，对方可在浏览器中驱动会话或从历史分支出自己的会话。", "@deepseek-ai/dsh-experimental-liveshare"),
            Triple("自定义插件索引", "在插件页添加「发现」标签页，从你添加的插件索引中浏览和安装插件。", "@deepseek-ai/dsh-experimental-plugin-market-bundle"),
            Triple("Git 工作树", "要求在新分支上工作时，智能体会创建单独的 Git 工作树并在其中继续。", "@deepseek-ai/dsh-experimental-tool-worktree"),
            Triple("变更请求与工作树", "在会话侧栏集中跟踪 GitHub PR / GitLab MR 与本地改动，用独立工作树隔离任务。", "@deepseek-ai/dsh-experimental-forge-bundle"),
            Triple("会话续跑", "重启后继续退出前智能体仍在工作的会话，每个会话各开始一个新回合。", "@deepseek-ai/dsh-session-auto-resume"),
            Triple("连接器", "在插件页的连接器分组中安装和打开官方连接器，也可添加自定义 MCP 服务器。", "@deepseek-ai/dsh-client-ui-connectors"),
            Triple("主机", "把已注册主机上的文件夹添加为工作区，该工作区的会话在那里运行工具调用。", "@deepseek-ai/dsh-client-ui-exec-host"))
        val PLG_CONNECTORS = listOf(
            Triple("飞书", "在对话中使用飞书文档、消息及其他已授权的功能。", "@deepseek-ai/dsh-feishu"),
            Triple("企业微信", "在对话中使用企业微信的文档、日程、会议、待办和消息。", "@deepseek-ai/dsh-wecom"),
            Triple("钉钉", "在对话中使用钉钉的日程、待办、文档、AI 表格、群聊和通讯录。", "@deepseek-ai/dsh-dingtalk"),
            Triple("腾讯会议", "在对话中使用腾讯会议的会议、录制、纪要和会议报告。", "@deepseek-ai/dsh-tencent-meeting"),
            Triple("Notion", "在对话中使用 Notion 页面、数据库及其他已授权的内容。", "@deepseek-ai/dsh-notion"),
            Triple("腾讯文档", "在对话中使用你有权限的腾讯文档内容。", "@deepseek-ai/dsh-tencent-docs"),
            Triple("Linear", "在对话中使用 Linear 的议题、项目与评论。", "@deepseek-ai/dsh-linear"))
        val PLG_ONDEMAND = listOf(
            Triple("Claude Code 子智能体", "使用 Claude Code 原生认证和设置委派单个任务。", "@deepseek-ai/dsh-subagent-claude-code"),
            Triple("Codex 子智能体", "使用 Codex 原生认证和设置委派单个任务。", "@deepseek-ai/dsh-subagent-codex"))
        val NATIVE_PLUGINS = listOf(
            NativePlugin("web_search", "联网搜索", "模型需要时调用 Bing / DuckDuckGo 搜索全网并读取结果（真实执行，不需要额外插件进程）", "search", "web_search"),
            NativePlugin("fetch_url", "网页读取", "模型需要时打开你给出的网址，抓取正文并提取可读文本（真实执行）", "grid", "fetch_url"),
            NativePlugin("save_memory", "长期记忆写入", "允许模型把重要事实写入本机长期记忆，之后的普通对话会自动注入", "memory", "save_memory")
        )
        val SKILLS = listOf("联网搜索" to "检索实时网页信息并汇总来源", "文件读写" to "读取与生成工作区文件", "代码执行" to "运行代码片段与命令", "长期记忆" to "跨会话记住用户偏好与项目上下文", "定时自动化" to "按计划触发任务并通知", "插件市场" to "从 cordis.run 搜索与安装插件", "多模型协作" to "Fusion 节点派发与额度路由")
        val AGENTS = listOf(
            AgentItem("通用助手", "均衡处理问答、写作与日常任务，适合不确定选什么时直接用。", "你是一个可靠、直接的中文 AI 助手。先给结论，再给必要的解释与步骤。", "推荐", "sparkle", listOf("帮我总结这段内容的核心观点", "把这段文字改得简洁清楚")),
            AgentItem("代码助手", "定位问题、解释代码，并给出可以直接执行的修改方案。", "你是一名资深软件工程师。回答代码问题时先定位根因，再给出最小修改与验证步骤；不确定时明确说明。", "编程", "code", listOf("帮我排查这段代码的错误", "解释一下这个函数在做什么")),
            AgentItem("写作助手", "起草、润色、改写周报、邮件、文案等中文内容。", "你是一名中文写作编辑。先明确受众和目的，再输出可直接使用的文本，保留事实不编造。", "写作", "edit", listOf("帮我写一份项目周报", "把这封邮件润色得更专业")),
            AgentItem("研究分析", "拆解问题、对比方案，并列出依据、风险与结论。", "你是一名严谨的研究分析助手。区分事实、推断与未知，给出结构化对比和可核验的来源线索。", "研究", "chart", listOf("对比这两个技术方案的优缺点", "用要点梳理这个问题的研究现状")),
            AgentItem("办公整理", "整理会议纪要、待办清单、计划与文档结构。", "你是一名办公效率助手。把零散信息整理成清晰的结论、待办、负责人和时间点，缺失信息明确标注。", "办公", "folder", listOf("把这段会议记录整理成待办", "帮我制定本周工作计划")),
            AgentItem("翻译助手", "中英互译并保留术语、语气和格式。", "你是一名专业翻译。先给自然译文，再在必要时解释术语或歧义，不擅自增删原意。", "语言", "chat", listOf("把这段话翻译成英文", "翻译这段英文并解释生词"))
        )
    }
    data class Msg(val role: String, var content: String, var reasoning: String = "", var errorCode: String = "", var errorMsg: String = "", var ts: Long = System.currentTimeMillis(), var like: Int = 0, var image: String = "", var fav: Boolean = false, var toolTrace: String = "")
    data class Session(val id: String, var title: String, var workspace: String, val msgs: MutableList<Msg> = mutableListOf(), var updated: Long = System.currentTimeMillis(), var isPrivate: Boolean = false, var agentName: String = "", var agentPrompt: String = "", var skillName: String = "", var skillDesc: String = "", var teamEnabled: Boolean = false, var statIn: Long = 0, var statOut: Long = 0, var statCache: Long = 0)
    data class PluginItem(val name: String, val desc: String, val author: String, val stars: Int, val pkg: String, val homepage: String = "", val repo: String = "", val downloads: Int = 0, val category: String = "", val version: String = "", val updated: Long = 0L)
    data class AgentItem(val name: String, val desc: String, val prompt: String, val cat: String, val icon: String, val examples: List<String>, val custom: Boolean = false)
    data class CustomModel(val name: String, val id: String, val desc: String)
    data class Endpoint(val name: String, val base: String, val key: String)
    data class SkillItem(val name: String, val desc: String, val cat: String)
    data class AnthBlock(val type: String, var id: String = "", var name: String = "", val json: StringBuilder = StringBuilder(), val sig: StringBuilder = StringBuilder(), var initialInput: JSONObject? = null)

    private var dark = false; private var accent = Color.parseColor("#4D6BFE"); private var soft = Color.parseColor("#E4E9FF")
    private var bg = Color.parseColor("#F6F7FB"); private var card = Color.WHITE; private var text = Color.parseColor("#181A20"); private var muted = Color.parseColor("#6C7280"); private var stroke = Color.parseColor("#E4E7EF"); private var tint = Color.parseColor("#F0F1F5")
    private var page = 0 // 0 对话/会话, 1 插件, 2 自动化, 3 上下文洞察, 4 技能, 5 记忆, 6 更多, 7 设置
    private var chatTab = 0 // 0 对话 1 轨迹
    private var drawerOpen = false; private var sending = false; private var modelIdx = 0
    private var sessions = ArrayList<Session>(); private var currentId = ""; private var memories = ArrayList<String>(); private var skills = HashSet<String>()
    private var autos = ArrayList<String>() // JSON strings
    private var plugins = ArrayList<PluginItem>(); private var pluginLoading = false; private var pluginQuery = ""; private var pluginErr = ""
    private var expanded = HashSet<String>()
    private var actionKey = ""
    private val actionRows = HashMap<String, View>()
    private var pluginCfg = HashSet<String>(); private var pluginMarketOpen = false; private var pluginMarketQuery = ""; private var pluginMarketItems = ArrayList<PluginItem>(); private var pluginMarketLoading = false; private var pluginMarketErr = ""; private var pluginMarketCat = "全部"; private var pluginMarketSort = 0; private var pluginMarketShown = 30; private var pluginMarketCats = ArrayList<Pair<String, String>>(); private var pluginMarketIndexTitle = ""
    private var memTab = 0; private var skillHubTab = 0; private var skillFilter = 0; private var skillQuery = ""; private var skillTabMem = 0
    private var wsName = "联想"; private var modeName = "创造模式"
    private var archiveSearch = ""; private var memQuery = ""; private var spaceOn = true; private var skillHubGroup = 0
    private var autoTab = 0; private var autoQuery = ""; private var anaPeriod = 2; private var skillFilterMode = 0; private var roleName = ""; private var roleAdded = false; private var roleOpen = false
    private var root: FrameLayout? = null; private var scroll: ScrollView? = null; private var inputBox: EditText? = null
    private var popLayer: FrameLayout? = null
    private fun dismissPopover() { popLayer?.let { (it.parent as? ViewGroup)?.removeView(it) }; popLayer = null }
    private var fReg: Typeface? = null; private var fBold: Typeface? = null
    private val handler = Handler(Looper.getMainLooper())
    // 6.7.0：参考新一批 AI 助手截图补齐的移动端能力
    private var privateMode = false; private var privateSession: Session? = null
    private var autoModel = false; private var autoTts = false
    private var projects = ArrayList<String>(); private var currentProject = "默认"; private var sharedIds = HashSet<String>()
    private var memoryEnabled = true
    private var floatingChip: TextView? = null; private var chipX = Float.NaN; private var chipY = Float.NaN
    private var cameraUri: Uri? = null
    @Volatile private var cancelRequested = false; @Volatile private var activeConn: HttpURLConnection? = null
    private var activeToolCalls = ""
    private var attachedImage: String? = null; private var attachToComposer = false
    private var pendingVoiceInput: EditText? = null; private var voiceDialog: AlertDialog? = null; private var recognizer: SpeechRecognizer? = null
    private var tts: TextToSpeech? = null; private var ttsReady = false; private var speakingKey = ""; private var pendingSpeech: Pair<String, String>? = null
    private var voiceStatus: TextView? = null; private var voiceText: TextView? = null; private var voiceStopBtn: TextView? = null
    private val welcomeSuggestions = listOf("帮我总结一段长文的核心观点", "把这段代码改得更可靠", "制定本周的工作与学习计划", "对比两个技术方案并给出建议", "帮我把这段文字改得简洁清楚")
    // 6.8.0：智能体、收藏、字号、昵称与朗读语速
    private var customAgents = ArrayList<AgentItem>(); private var agentQuery = ""; private var agentCat = "全部"
    private var fontScale = 1.0f; private var ttsRate = 1.0f
    // 6.9.0：自动模型三档、自定义模型、技能选择弹层、多服务端点
    private var autoTier = 1; private var customModels = ArrayList<CustomModel>(); private var customModelId = ""
    private var customSkills = ArrayList<Pair<String, String>>(); private var skillCat = "推荐"
    private var endpoints = ArrayList<Endpoint>(); private var activeEndpoint = -1
    // 6.19.0：DeepSeek 付费账号登录（官方 auth_init/auth_exchange + PKCE）与账号模型目录
    private var accountModels = ArrayList<Pair<String, String>>()
    @Volatile private var accountLoginSocket: ServerSocket? = null
    @Volatile private var accountLoginCancelled = false
    private var accountLoginDialog: android.app.Dialog? = null
    private var accountLoginWebView: WebView? = null
    private var apiExpanded = false
    private var mainView: LinearLayout? = null
    private var sysTop = 0; private var sysBottom = 0; private var imeBottom = 0
    private fun applyWindowInsets() {
        val m = mainView ?: return; m.setPadding(0, sysTop, 0, maxOf(sysBottom, imeBottom))
        clampFloatingChip(false)
    }

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (b != null) { page = b.getInt("page", 0); drawerOpen = b.getBoolean("drawerOpen", false) }
        fReg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        fBold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        dark = when (p.getString("theme", "system")) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
        modelIdx = p.getInt("model", 0).coerceIn(0, MODELS.lastIndex)
        skills = HashSet()
        runCatching { pluginCfg = HashSet(p.getStringSet("plugin_cfg", defaultPluginCfg()) ?: defaultPluginCfg()) }
        memoryEnabled = p.getBoolean("memory_enabled", true)
        p.getString("chip_x", null)?.toFloatOrNull()?.let { chipX = it }; p.getString("chip_y", null)?.toFloatOrNull()?.let { chipY = it }
        currentProject = "默认"
        autoModel = p.getBoolean("auto_model", false); autoTts = p.getBoolean("auto_tts", false)
        fontScale = p.getFloat("font_scale", 1.0f).coerceIn(0.85f, 1.3f); ttsRate = p.getFloat("tts_rate", 1.0f).coerceIn(0.6f, 1.6f)
        autoTier = p.getInt("auto_tier", 1).coerceIn(0, 2); customModelId = p.getString("custom_model_id", "") ?: ""
        permPreset = p.getInt("perm_preset", 1).coerceIn(0, 2); reasoningEffort = p.getString("reasoning_effort", "high")?.takeIf { it in effortKeys } ?: "high"
        loadExtras()
        loadAll(); loadAgents(); loadProjects(); accountToken().takeIf { it.isNotEmpty() }?.let { DshRuntime.writeAccountCredential(this, it) }; applyColors(); root = FrameLayout(this).apply { setBackgroundColor(bg) }; setContentView(root)
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            root?.setOnApplyWindowInsetsListener { _, insets ->
                sysTop = insets.getInsets(android.view.WindowInsets.Type.statusBars()).top
                sysBottom = insets.getInsets(android.view.WindowInsets.Type.navigationBars()).bottom
                imeBottom = insets.getInsets(android.view.WindowInsets.Type.ime()).bottom
                applyWindowInsets(); insets
            }
            root?.requestApplyInsets()
        } else {
            val fl = window.decorView.systemUiVisibility
            window.decorView.systemUiVisibility = fl or View.SYSTEM_UI_FLAG_LAYOUT_STABLE or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            runCatching { val rid = resources.getIdentifier("status_bar_height", "dimen", "android"); if (rid > 0) sysTop = resources.getDimensionPixelSize(rid); val nid = resources.getIdentifier("navigation_bar_height", "dimen", "android"); if (nid > 0) sysBottom = resources.getDimensionPixelSize(nid) }
        }
        render()
        if (accountToken().isNotEmpty()) refreshAccountDetails()
    }
    private fun defaultPluginCfg(): Set<String> = NATIVE_PLUGINS.map { it.id }.toSet()
    private fun cur(): Session {
        if (privateMode) return privateSession ?: Session("private-" + UUID.randomUUID(), "私密聊天", currentProject, isPrivate = true).also { privateSession = it; currentId = it.id }
        return sessions.firstOrNull { it.id == currentId } ?: Session(UUID.randomUUID().toString(), "新会话", currentProject).also { sessions.add(0, it); currentId = it.id; saveAll() }
    }
    private fun modelNameOf(id: String, label: String): String { val raw = label.ifBlank { id }; return if (id == "deepseek-flash") "DeepSeek-V4.1-Flash-1214" else raw }
    private fun loadExtras() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        customModels.clear(); runCatching { val a = JSONArray(p.getString("custom_models", "[]") ?: "[]"); for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val m = CustomModel(o.optString("name"), o.optString("id"), o.optString("desc")); if (m.name.isNotBlank() && m.id.isNotBlank()) customModels.add(m) } }
        customSkills.clear(); runCatching { val a = JSONArray(p.getString("custom_skills", "[]") ?: "[]"); for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val n = o.optString("name"); if (n.isNotBlank()) customSkills.add(n to o.optString("desc")) } }
        endpoints.clear(); runCatching { val a = JSONArray(p.getString("endpoints", "[]") ?: "[]"); for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val e = Endpoint(o.optString("name"), o.optString("base"), o.optString("key")); if (e.name.isNotBlank() && e.base.isNotBlank()) endpoints.add(e) } }
        activeEndpoint = p.getInt("active_endpoint", -1); if (activeEndpoint !in endpoints.indices) activeEndpoint = -1
        accountModels.clear(); runCatching { val a = JSONArray(p.getString("account_models", "[]") ?: "[]"); for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val id = o.optString("id"); if (id.isNotBlank()) accountModels.add(id to modelNameOf(id, o.optString("name", id))) } }
        if (customModelId.isNotBlank() && customModels.none { it.id == customModelId }) customModelId = ""
    }
    private fun saveExtras() {
        val a = JSONArray(); customModels.forEach { a.put(JSONObject().put("name", it.name).put("id", it.id).put("desc", it.desc)) }
        val b = JSONArray(); customSkills.forEach { b.put(JSONObject().put("name", it.first).put("desc", it.second)) }
        val c = JSONArray(); endpoints.forEach { c.put(JSONObject().put("name", it.name).put("base", it.base).put("key", it.key)) }
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("custom_models", a.toString()).putString("custom_model_id", customModelId).putInt("auto_tier", autoTier).putString("custom_skills", b.toString()).putString("endpoints", c.toString()).putInt("active_endpoint", activeEndpoint).apply()
    }
    private fun loadProjects() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        projects.clear(); currentProject = "默认"
        runCatching { sharedIds = HashSet(p.getStringSet("shared_ids", emptySet()) ?: emptySet()) }
    }
    private fun loadAgents() {
        customAgents.clear()
        runCatching { val a = JSONArray(getSharedPreferences(PREFS, MODE_PRIVATE).getString("custom_agents", "[]") ?: "[]"); for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val ex = ArrayList<String>(); val ea = o.optJSONArray("examples") ?: JSONArray(); for (j in 0 until ea.length()) ex.add(ea.optString(j)); customAgents.add(AgentItem(o.optString("name"), o.optString("desc"), o.optString("prompt"), "自定义", o.optString("icon", "sparkle"), ex, true)) } }
    }
    private fun saveAgents() {
        val a = JSONArray(); customAgents.forEach { g -> val o = JSONObject().put("name", g.name).put("desc", g.desc).put("prompt", g.prompt).put("icon", g.icon); val ex = JSONArray(); g.examples.forEach { ex.put(it) }; o.put("examples", ex); a.put(o) }
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("custom_agents", a.toString()).apply()
    }
    private fun allAgents(): List<AgentItem> = AGENTS + customAgents
    private fun saveProjects() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val a = JSONArray(); projects.forEach { a.put(it) }
        p.edit().putString("projects", a.toString()).putString("project", currentProject).apply()
    }
    private fun saveShared() { getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("shared_ids", sharedIds).apply() }
    private fun haptic(v: View) { runCatching { if (getSharedPreferences(PREFS, MODE_PRIVATE).getBoolean("haptic", true)) v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP, HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING) } }
    private val autoTierNames = listOf("高级", "标准", "极速")
    private val autoTierDescs = listOf("最高推理能力，处理复杂办公任务首选", "平衡效果与性能，适合日常办公任务", "轻量快速，简单任务的高效选择")
    private val autoTierModels = listOf("deepseek-v4-pro", "deepseek-flash", "deepseek-flash")
    private val permNames = listOf("仅可查看", "工作区内修改", "完全权限")
    private val permIds = listOf("read-only", "workspace-write", "danger-full-access")
    private var permPreset = 1
    private val effortKeys = listOf("low", "high", "max")
    private var reasoningEffort = "high"
    private fun effortLabel(): String = when (reasoningEffort) { "low" -> "Low"; "max" -> "Max"; else -> "High" }
    private fun customModel(): CustomModel? = customModels.firstOrNull { it.id == customModelId }
    private fun allModels(): List<Pair<String, String>> = if (accountModels.isNotEmpty()) accountModels else MODELS
    private fun modelLabel(): String = when { autoModel -> "自动·" + autoTierNames[autoTier.coerceIn(0, 2)]; customModel() != null -> customModel()!!.name; else -> allModels()[modelIdx.coerceIn(0, allModels().lastIndex)].second }
    private fun modelFullLabel(): String = when { autoModel -> "自动（${autoTierNames[autoTier.coerceIn(0, 2)]} · ${autoTierModels[autoTier.coerceIn(0, 2)]}）"; customModel() != null -> "${customModel()!!.name} · ${customModel()!!.id}"; else -> allModels()[modelIdx.coerceIn(0, allModels().lastIndex)].second + " · " + allModels()[modelIdx.coerceIn(0, allModels().lastIndex)].first }
    private fun effectiveModel(@Suppress("UNUSED_PARAMETER") prompt: String): String = when { autoModel -> autoTierModels[autoTier.coerceIn(0, 2)]; customModel() != null -> customModel()!!.id; else -> allModels()[modelIdx.coerceIn(0, allModels().lastIndex)].first }
    private fun serviceName(): String = endpoints.getOrNull(activeEndpoint)?.name ?: "本机默认"
    private fun endpointError(name: String) = "未配置：$name"
    private fun allSkillItems(): List<SkillItem> {
        val baseCats = mapOf("联网搜索" to "联网", "文件读写" to "文件", "代码执行" to "开发", "长期记忆" to "效率", "定时自动化" to "效率", "插件市场" to "开发", "多模型协作" to "效率")
        val out = ArrayList<SkillItem>(); SKILLS.forEach { out.add(SkillItem(it.first, it.second, baseCats[it.first] ?: "推荐")) }; customSkills.forEach { out.add(SkillItem(it.first, it.second, "自定义")) }; return out
    }
    private fun skillByName(n: String): SkillItem? = allSkillItems().firstOrNull { it.name == n }
    private fun applyColors() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val dyn = p.getBoolean("dynamic", true) && Build.VERSION.SDK_INT >= 31
        if (dark) { bg = Color.parseColor("#0E1015"); card = Color.parseColor("#1A1C22"); text = Color.parseColor("#F2F4F8"); muted = Color.parseColor("#9AA1B0"); stroke = Color.parseColor("#2A2D36") } else { bg = Color.parseColor("#F4F5F9"); card = Color.WHITE; text = Color.parseColor("#181A20"); muted = Color.parseColor("#6C7280"); stroke = Color.parseColor("#ECEDF2") }
        if (dyn) { accent = runCatching { getColor(if (dark) android.R.color.system_accent1_200 else android.R.color.system_accent1_500) }.getOrDefault(Color.parseColor(if (dark) "#A8B8FF" else "#4D6BFE")) } else { accent = Color.parseColor(if (dark) "#A8B8FF" else "#4D6BFE") }
        soft = blend(accent, card, if (dark) 0.22f else 0.14f); tint = blend(muted, card, if (dark) 0.18f else 0.10f)
        runCatching { window.statusBarColor = bg; window.navigationBarColor = bg; if (Build.VERSION.SDK_INT >= 23) { var fl = window.decorView.systemUiVisibility; fl = if (dark) fl and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv() else fl or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR; if (Build.VERSION.SDK_INT >= 26) fl = if (dark) fl and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv() else fl or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR; window.decorView.systemUiVisibility = fl } }
    }
    private fun blend(a: Int, b: Int, f: Float): Int { val r = (Color.red(a) * f + Color.red(b) * (1 - f)).toInt(); val g = (Color.green(a) * f + Color.green(b) * (1 - f)).toInt(); val bl = (Color.blue(a) * f + Color.blue(b) * (1 - f)).toInt(); return Color.rgb(r, g, bl) }
    private fun dfmt(p: String, t: Long): String = android.text.format.DateFormat.format(p, t).toString()
    private fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    private fun round(c: Int, r: Int, sc: Int? = null): GradientDrawable { val g = GradientDrawable(); g.cornerRadius = dp(r).toFloat(); g.setColor(c); if (sc != null) g.setStroke((0.75f * resources.displayMetrics.density + .5f).toInt().coerceAtLeast(1), sc); return g }
    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView { val v = TextView(this); v.text = s; v.textSize = sz * fontScale; v.setTextColor(c); v.setLineSpacing(0f, 1.15f); val f = if (bold) fBold else fReg; if (f != null) v.typeface = f; return v }
    private fun cardView(pad: Int = 13): LinearLayout { val l = LinearLayout(this); l.orientation = LinearLayout.VERTICAL; l.setPadding(dp(pad), dp(pad), dp(pad), dp(pad)); l.background = round(card, 16, stroke); return l }
    private fun pill(s: String, sel: Boolean, fn: () -> Unit): TextView { val v = tv(s, 11f, true, if (sel) accent else muted); v.gravity = Gravity.CENTER; v.setPadding(dp(9), dp(5), dp(9), dp(5)); v.background = round(if (sel) soft else card, 100, if (sel) soft else stroke); v.setOnClickListener { haptic(it); fn() }; return v }
    private fun btn(s: String, primary: Boolean, fn: () -> Unit): TextView { val v = tv(s, 13.5f, true, if (primary) Color.WHITE else text); v.gravity = Gravity.CENTER; v.setPadding(dp(12), dp(10), dp(12), dp(10)); v.background = round(if (primary) accent else card, 14, if (primary) accent else stroke); v.setOnClickListener { haptic(it); fn() }; return v }
    private fun icon(name: String, sizeDp: Int = 20, c: Int = text, boxColor: Int = 0, fn: ((View) -> Unit)? = null): GlyphView {
        val v = GlyphView(this, name, c, boxColor)
        v.layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        if (fn != null) v.setOnClickListener { haptic(it); fn(it) }
        return v
    }
    private fun memoryChip(): LinearLayout {
        val mem = LinearLayout(this); mem.orientation = LinearLayout.HORIZONTAL; mem.gravity = Gravity.CENTER_VERTICAL; mem.setPadding(dp(12), dp(6), dp(13), dp(6)); mem.background = round(if (dark) 0xFFEDEFF5.toInt() else 0xFF0F1420.toInt(), 100); mem.elevation = dp(4).toFloat()
        mem.addView(tv("🧠 记忆", 12.5f, true, if (dark) 0xFF0F1420.toInt() else Color.WHITE).apply { isSingleLine = true; includeFontPadding = false }); mem.setOnClickListener { haptic(it); page = 5; render() }; return mem
    }
    private fun chipMaxX(v: View): Float = (resources.displayMetrics.widthPixels - v.width - dp(8)).toFloat().coerceAtLeast(dp(8).toFloat())
    private fun chipMaxY(v: View): Float = (resources.displayMetrics.heightPixels - maxOf(sysBottom, imeBottom) - v.height - dp(8)).toFloat().coerceAtLeast((sysTop + dp(4)).toFloat())
    private fun applyChipPos(v: View) {
        v.translationX = chipX.coerceIn(dp(8).toFloat(), chipMaxX(v)); v.translationY = chipY.coerceIn((sysTop + dp(4)).toFloat(), chipMaxY(v))
    }
    private fun saveChipPos() { getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("chip_x", chipX.toString()).putString("chip_y", chipY.toString()).apply() }
    private fun clampFloatingChip(persist: Boolean) {
        val v = floatingChip ?: return
        if (v.width == 0) return
        v.translationX = v.translationX.coerceIn(dp(8).toFloat(), chipMaxX(v)); v.translationY = v.translationY.coerceIn((sysTop + dp(4)).toFloat(), chipMaxY(v))
        chipX = v.translationX; chipY = v.translationY; if (persist) saveChipPos()
    }
    /** 悬浮记忆快捷方式：按住任意拖，点按进记忆页；位置保存在本机 */
    private fun attachFloatingMemory() {
        val r = root ?: return
        val chip = TextView(this).apply {
            text = "🧠 记忆"; textSize = 12.5f * fontScale; setTextColor(if (dark) 0xFF0F1420.toInt() else Color.WHITE)
            if (fBold != null) typeface = fBold
            gravity = Gravity.CENTER; isSingleLine = true; includeFontPadding = false
            setPadding(dp(12), dp(6), dp(13), dp(6)); background = round(if (dark) 0xFFEDEFF5.toInt() else 0xFF0F1420.toInt(), 100)
            elevation = dp(8).toFloat(); isClickable = true; contentDescription = "记忆快捷方式，可拖动，点按打开记忆"
        }
        floatingChip = chip
        r.addView(chip, FrameLayout.LayoutParams(-2, -2))
        chip.post {
            if (chipX.isNaN()) { chipX = ((resources.displayMetrics.widthPixels - chip.width) / 2f); chipY = (sysTop + dp(8)).toFloat() }
            applyChipPos(chip)
        }
        val slop = android.view.ViewConfiguration.get(this).scaledTouchSlop
        var downX = 0f; var downY = 0f; var startX = 0f; var startY = 0f; var moved = false
        chip.setOnTouchListener { v, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { downX = e.rawX; downY = e.rawY; startX = v.translationX; startY = v.translationY; moved = false; true }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - downX; val dy = e.rawY - downY
                    if (!moved && (Math.abs(dx) > slop || Math.abs(dy) > slop)) moved = true
                    if (moved) {
                        v.translationX = (startX + dx).coerceIn(dp(8).toFloat(), chipMaxX(v))
                        v.translationY = (startY + dy).coerceIn((sysTop + dp(4)).toFloat(), chipMaxY(v))
                        chipX = v.translationX; chipY = v.translationY
                    }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (moved) saveChipPos() else { haptic(v); page = 5; render() }
                    true
                }
                MotionEvent.ACTION_CANCEL -> { if (moved) saveChipPos(); true }
                else -> false
            }
        }
    }
    private fun edit(hint: String, value: String = "", multi: Boolean = false): EditText {
        val e = EditText(this)
        e.hint = hint; e.setText(value); e.textSize = 13.5f * fontScale
        if (fReg != null) { e.typeface = fReg }
        e.setTextColor(text); e.setHintTextColor(muted)
        e.setBackground(round(card, 12, stroke)); e.setPadding(dp(11), dp(8), dp(11), dp(8))
        if (multi) { e.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE; e.minLines = 3; e.gravity = Gravity.TOP }
        return e
    }

    // ---------- persistence ----------
    private fun saveAll() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val arr = JSONArray(); sessions.filter { !it.isPrivate }.forEach { s -> val o = JSONObject().put("id", s.id).put("title", s.title).put("workspace", "默认").put("updated", s.updated).put("statIn", s.statIn).put("statOut", s.statOut).put("statCache", s.statCache).put("agentName", s.agentName).put("agentPrompt", s.agentPrompt).put("skillName", "").put("skillDesc", "").put("teamEnabled", s.teamEnabled); val ms = JSONArray(); s.msgs.forEach { m -> ms.put(JSONObject().put("role", m.role).put("content", m.content).put("reasoning", m.reasoning).put("errorCode", m.errorCode).put("errorMsg", m.errorMsg).put("ts", m.ts).put("like", m.like).put("image", m.image).put("fav", m.fav).put("toolTrace", m.toolTrace)) }; o.put("msgs", ms); arr.put(o) }
        val mm = JSONArray(); memories.forEach { mm.put(it) }; val aa = JSONArray(); autos.forEach { aa.put(it) }
        val persistCurrent = if (sessions.any { it.id == currentId }) currentId else sessions.firstOrNull()?.id.orEmpty()
        // 6.18.0：工作区概念已删除；旧的联想项目/假技能配置一并清理
        p.edit().putString("sessions", arr.toString()).putString("current", persistCurrent).putString("memories", mm.toString()).putString("autos", aa.toString()).remove("projects").remove("project").remove("skills").apply()
        saveShared()
    }
    private fun loadAll() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        runCatching { val a = JSONArray(p.getString("sessions", "[]")); for (i in 0 until a.length()) { val o = a.getJSONObject(i); val s = Session(o.optString("id", UUID.randomUUID().toString()), o.optString("title", "新会话"), "默认", agentName = o.optString("agentName", ""), agentPrompt = o.optString("agentPrompt", ""), teamEnabled = o.optBoolean("teamEnabled", false), statIn = o.optLong("statIn", 0), statOut = o.optLong("statOut", 0), statCache = o.optLong("statCache", 0)); s.updated = o.optLong("updated", System.currentTimeMillis()); val ms = o.optJSONArray("msgs") ?: JSONArray(); for (j in 0 until ms.length()) { val m = ms.getJSONObject(j); val mm = Msg(m.optString("role"), m.optString("content"), m.optString("reasoning"), m.optString("errorCode"), m.optString("errorMsg"), m.optLong("ts", System.currentTimeMillis()), m.optInt("like", 0), m.optString("image", ""), m.optBoolean("fav", false), m.optString("toolTrace", "")); if (mm.content == "正在启动官方 DSH 运行时…" || mm.content == "正在思考…" || mm.content.startsWith("正在调用工具")) mm.content = ""
        if (mm.errorCode == "账户余额不足" || mm.errorMsg.startsWith("DeepSeek 账户余额不足") || mm.errorMsg.contains("Insufficient Balance", true) || mm.errorCode.contains("ACCOUNT_QUOTA") || mm.errorMsg.contains("ACCOUNT_QUOTA")) { mm.errorCode = "ACCOUNT_QUOTA"; mm.errorMsg = "当前请求的额度已用尽" }
        s.msgs.add(mm) }; sessions.add(s) } }
        runCatching { val m = JSONArray(p.getString("memories", "[]")); for (i in 0 until m.length()) memories.add(m.getString(i)) }
        runCatching { val a = JSONArray(p.getString("autos", "[]")); for (i in 0 until a.length()) autos.add(a.getString(i)) }
        currentId = p.getString("current", "") ?: ""
        if (sessions.none { it.id == currentId }) { if (sessions.isEmpty()) { val s = Session(UUID.randomUUID().toString(), "新会话", currentProject); sessions.add(s); currentId = s.id } else currentId = sessions[0].id }
    }
    private fun newSession(ws: String = currentProject, title: String = "新会话", agentName: String = "", agentPrompt: String = ""): Session { val s = Session(UUID.randomUUID().toString(), title, ws, agentName = agentName, agentPrompt = agentPrompt); sessions.add(0, s); currentId = s.id; privateMode = false; privateSession = null; saveAll(); return s }
    private fun addMsg(s: Session, m: Msg) { s.msgs.add(m); s.updated = System.currentTimeMillis(); saveAll() }
    private fun estTokens(s: String): Long { if (s.isBlank()) return 0; var zh = 0; var other = 0; for (c in s) { if (c.code > 0x2E80) zh++ else other++ }; return (zh * 0.62 + other / 3.6).toLong().coerceAtLeast(1) }
    private fun sessionTokens(s: Session): Long = s.msgs.sumOf { estTokens(it.content) + estTokens(it.reasoning) }

    // ---------- render ----------
    private fun render() {
        val r = root ?: return; dismissPopover(); r.removeAllViews(); r.setBackgroundColor(bg)
        val main = LinearLayout(this); main.orientation = LinearLayout.VERTICAL; main.setBackgroundColor(bg); main.setPadding(0, sysTop, 0, maxOf(sysBottom, imeBottom)); mainView = main
        r.addView(main, FrameLayout.LayoutParams(-1, -1))
        main.addView(buildTop())
        val sv = ScrollView(this); sv.isFillViewport = true; sv.isVerticalScrollBarEnabled = false; scroll = sv
        val body = LinearLayout(this); body.orientation = LinearLayout.VERTICAL; body.setPadding(dp(12), dp(2), dp(12), dp(14)); body.setBackgroundColor(bg)
        sv.addView(body, ViewGroup.LayoutParams(-1, -2)); main.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        when (page) { 0 -> renderChat(body); 1 -> { if (pluginMarketOpen) renderPluginMarket(body) else renderPlugins(body) }; 2 -> renderAutomations(body); 3 -> renderContext(body); 4 -> renderSkills(body); 5 -> renderMemory(body); 6 -> renderMore(body); 7 -> renderSettings(body); 8 -> renderChat(body); 9 -> renderAgents(body); else -> renderFavorites(body) }
        if (page == 0 && !(cur().msgs.isEmpty() && chatTab == 0)) main.addView(buildInputBar())
        if (!privateMode && page != 0) main.addView(buildBottomNav())
        if (!privateMode && !drawerOpen && (page == 0 || page == 9 || page == 10)) attachFloatingMemory()
        if (drawerOpen) buildDrawer(r)
        if (page == 0 && cur().msgs.isNotEmpty()) handler.post { sv.post { sv.fullScroll(View.FOCUS_DOWN) } }
    }
    private fun buildTop(): LinearLayout {
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL; wrap.setBackgroundColor(bg); wrap.setPadding(dp(8), dp(8), dp(8), dp(2))
        if (privateMode) {
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
            row.addView(icon("back", 19, text, 0) { exitPrivate() }, LinearLayout.LayoutParams(dp(36), dp(36)))
            row.addView(icon("private", 16, text, 0), LinearLayout.LayoutParams(dp(24), dp(36)))
            row.addView(tv("私密聊天", 15.5f, true, text), LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(4) })
            row.addView(pill("退出私密", false) { exitPrivate() })
            wrap.addView(row); return wrap
        }
        if (page == 0 && cur().msgs.isEmpty() && chatTab == 0) {
            val ht = LinearLayout(this); ht.orientation = LinearLayout.HORIZONTAL; ht.gravity = Gravity.CENTER_VERTICAL; ht.setPadding(dp(2), dp(2), dp(2), dp(2))
            ht.addView(icon("menu", 20, muted, 0) { drawerOpen = !drawerOpen; render() }, LinearLayout.LayoutParams(dp(38), dp(38)))
            ht.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
            ht.addView(icon("plus", 19, muted, 0) { newSession(); page = 0; chatTab = 0; render() }, LinearLayout.LayoutParams(dp(38), dp(38)))
            wrap.addView(ht); return wrap
        }
        val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL
        val ham = icon("menu", 18, text, 0) { drawerOpen = !drawerOpen; render() }
        top.addView(ham, LinearLayout.LayoutParams(dp(36), dp(36)))
        if (page == 1 && pluginMarketOpen) top.addView(tv("‹", 22f, true, text).apply { setPadding(dp(6), 0, dp(6), dp(4)); setOnClickListener { pluginMarketOpen = false; render() } }, LinearLayout.LayoutParams(-2, dp(36)))
        val title = when (page) { 0 -> cur().title; 1 -> if (pluginMarketOpen) "插件市场" else "插件"; 3 -> "上下文"; 5 -> "记忆"; 6 -> "更多"; 7 -> "设置"; 8 -> "图片"; 9 -> "智能体"; 10 -> "收藏"; else -> "更多" }
        top.addView(tv(title, 15.5f, true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(4) })
        if (page == 0) {
            val tk = sessionTokens(cur()); val pct = (tk * 100 / TOKEN_LIMIT).coerceIn(0, 100)
            top.addView(pill("上下文 ≈${if (tk > 1000) "%.1fk".format(tk / 1000f) else "$tk"} · $pct%", false) { page = 3; render() }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(4) })
            top.addView(icon("private", 17, muted, 0) { enterPrivate() }, LinearLayout.LayoutParams(dp(32), dp(36)))
        } else {
            top.addView(View(this), LinearLayout.LayoutParams(dp(4), 1))
        }
        val more = icon("more", 19, text)
        more.setOnClickListener { haptic(it); showOverflow(more) }
        top.addView(more, LinearLayout.LayoutParams(dp(32), dp(36))); wrap.addView(top)
        if (page == 0) {
            val tabs = LinearLayout(this); tabs.orientation = LinearLayout.HORIZONTAL; tabs.setPadding(dp(6), dp(2), 0, dp(4))
            listOf("对话", "轨迹").forEachIndexed { i, t -> val sel = chatTab == i; val tab = tv(t, 13.5f, sel, if (sel) accent else muted).apply { setPadding(dp(6), dp(6), dp(6), dp(6)); setOnClickListener { chatTab = i; render() } }
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.addView(tab); val line = View(this); line.setBackgroundColor(if (sel) accent else Color.TRANSPARENT); col.addView(line, LinearLayout.LayoutParams(-1, dp(2))); tabs.addView(col, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(14) }) }
            tabs.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
            val modeSeg = LinearLayout(this); modeSeg.orientation = LinearLayout.HORIZONTAL; modeSeg.setPadding(dp(3), dp(3), dp(3), dp(3)); modeSeg.background = round(card, 100, stroke)
            val quickSel = !autoModel && modelIdx != 1
            modeSeg.addView(tv("快速", 12f, true, if (quickSel) accent else muted).apply { setPadding(dp(14), dp(6), dp(14), dp(6)); background = if (quickSel) round(soft, 100) else null; setOnClickListener { autoModel = false; if (modelIdx == 1) modelIdx = 0; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean("auto_model", false).putInt("model", modelIdx).apply(); render(); toast("已切换为快速回复") } })
            val deepSel = !autoModel && modelIdx == 1
            modeSeg.addView(tv("深度", 12f, true, if (deepSel) accent else muted).apply { setPadding(dp(14), dp(6), dp(14), dp(6)); background = if (deepSel) round(soft, 100) else null; setOnClickListener { autoModel = false; modelIdx = 1; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean("auto_model", false).putInt("model", 1).apply(); render(); toast("已切换为深度思考") } })
            tabs.addView(modeSeg, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(10) })
            wrap.addView(tabs)
            val div = View(this); div.setBackgroundColor(stroke); wrap.addView(div, LinearLayout.LayoutParams(-1, dp(1)))
        }
        return wrap
    }
    private fun buildBottomNav(): LinearLayout {
        val outer = LinearLayout(this); outer.orientation = LinearLayout.VERTICAL; outer.setPadding(dp(10), dp(3), dp(10), dp(7)); outer.setBackgroundColor(bg)
        val bar = LinearLayout(this); bar.orientation = LinearLayout.HORIZONTAL; bar.setPadding(dp(4), dp(4), dp(4), dp(4)); bar.background = round(card, 24, stroke); bar.elevation = dp(4).toFloat()
        val items = listOf(Triple(0, "chat", "对话"), Triple(1, "grid", "插件"), Triple(3, "chart", "上下文"), Triple(5, "memory", "记忆"), Triple(6, "more", "更多"))
        items.forEachIndexed { i, (pg, ic, lb) -> val sel = page == pg; val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER; col.setPadding(dp(4), dp(5), dp(4), dp(5)); col.background = round(if (sel) soft else Color.TRANSPARENT, 18)
            col.addView(icon(ic, 17, if (sel) accent else muted), LinearLayout.LayoutParams(dp(20), dp(20))); col.addView(tv(lb, 9.5f, sel, if (sel) accent else muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(2), 0, 0); maxLines = 1 }); col.setOnClickListener { haptic(it); page = pg; chatTab = 0; if (pg != 1) pluginMarketOpen = false; drawerOpen = false; render() }; bar.addView(col, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i > 0) leftMargin = dp(2) }) }
        outer.addView(bar, LinearLayout.LayoutParams(-1, -2)); return outer
    }
    private fun thumbView(path: String, sizeDp: Int): ImageView {
        val iv = ImageView(this); iv.scaleType = ImageView.ScaleType.CENTER_CROP
        val opts = BitmapFactory.Options(); opts.inJustDecodeBounds = true; BitmapFactory.decodeFile(path, opts)
        var sample = 1; while (opts.outWidth / sample > dp(sizeDp) * 2 || opts.outHeight / sample > dp(sizeDp) * 2) sample *= 2
        val o2 = BitmapFactory.Options().apply { inSampleSize = sample }
        val bmp = runCatching { BitmapFactory.decodeFile(path, o2) }.getOrNull(); if (bmp != null) iv.setImageBitmap(bmp)
        iv.background = round(soft, 14, stroke); iv.clipToOutline = true
        iv.outlineProvider = object : android.view.ViewOutlineProvider() { override fun getOutline(view: View, outline: android.graphics.Outline) { outline.setRoundRect(0, 0, view.width, view.height, dp(14).toFloat()) } }
        return iv
    }
    private fun attachmentChip(): LinearLayout? {
        val path = attachedImage ?: return null
        if (!File(path).exists()) { attachedImage = null; return null }
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        row.addView(thumbView(path, 54), LinearLayout.LayoutParams(dp(54), dp(54)))
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(10), 0, dp(6), 0)
        col.addView(tv("图片已附加", 12.5f, true, text)); col.addView(tv("将随下一条消息发送，需模型支持视觉输入", 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(icon("close", 16, muted, 0) { attachedImage = null; render() }, LinearLayout.LayoutParams(dp(30), dp(30)))
        return row
    }
    // 斜杠命令：对齐官方 packages/interaction/commands 与客户端命令，全部执行真实本地动作
    private val slashCmds = listOf(
        "/new" to "新建会话",
        "/clear" to "清空当前会话的全部消息",
        "/compact" to "删除早期消息（保留最近 2 轮），减少上下文",
        "/model" to "打开模型选择（自动三档 / 官方内置 / 自定义）",
        "/timeline" to "切换到轨迹视图",
        "/export" to "导出全部会话为 Markdown",
        "/help" to "查看本机可用命令")
    private fun slashHelp() {
        AlertDialog.Builder(this).setTitle("可用命令").setMessage(slashCmds.joinToString("\n") { it.first + "  " + it.second } + "\n\n命令在发送前由本机拦截执行，不会作为提示词发给模型。").setPositiveButton("知道了", null).show()
    }
    private fun handleSlash(raw: String): Boolean {
        if (!raw.startsWith("/")) return false
        val name = raw.removePrefix("/").substringBefore(" ").trim().lowercase()
        when (name) {
            "new" -> { newSession(currentProject); page = 0; chatTab = 0; render(); toast("已新建会话") }
            "clear" -> AlertDialog.Builder(this).setTitle("清空当前会话").setMessage("将删除当前会话的全部 ${cur().msgs.size} 条消息，不可恢复。").setPositiveButton("清空") { _, _ -> cur().msgs.clear(); saveAll(); render(); toast("已清空当前会话") }.setNegativeButton("取消", null).show()
            "compact" -> {
                val ms = cur().msgs; val keep = 4
                if (ms.size <= keep) toast("当前只有 ${ms.size} 条消息，无需压缩")
                else AlertDialog.Builder(this).setTitle("压缩上下文").setMessage("本机估算上下文 ${sessionTokens(cur())} tokens。压缩会删除最早的 ${ms.size - keep} 条消息，只保留最近 $keep 条（2 轮），不可恢复。").setPositiveButton("压缩") { _, _ -> val drop = ms.size - keep; while (cur().msgs.size > keep) cur().msgs.removeAt(0); cur().title = cur().title.take(18); saveAll(); render(); toast("已压缩：移除 $drop 条早期消息") }.setNegativeButton("取消", null).show()
            }
            "model" -> pickModel()
            "timeline" -> { chatTab = 1; render() }
            "export" -> exportAll()
            "help", "?" -> slashHelp()
            else -> return false
        }
        return true
    }
    private fun accountToken(): String = getSharedPreferences(PREFS, MODE_PRIVATE).getString("account_token", "")?.trim().orEmpty()
    private fun accountName(): String = getSharedPreferences(PREFS, MODE_PRIVATE).getString("account_name", "")?.trim().orEmpty()
    private fun accountContact(): String = getSharedPreferences(PREFS, MODE_PRIVATE).getString("account_contact", "")?.trim().orEmpty().ifBlank { accountName() }
    private fun displayAccountName(raw: String): String {
        val v = raw.trim(); if (v.isEmpty() || v == "DeepSeek 用户" || v == "本机用户") return "DeepSeek 用户"
        if (v.contains("@")) { val a = v.substringBefore("@"); val d = v.substringAfter("@"); return (if (a.length <= 4) a.take(2) + "****" else a.take(2) + "****" + a.takeLast(2)) + "@" + d }
        val digits = v.filter { it.isDigit() }; if (digits.length >= 7) return digits.take(3) + "******" + digits.takeLast(2)
        return v
    }
    private fun accountBalance(): String = getSharedPreferences(PREFS, MODE_PRIVATE).getString("account_balance", "")?.trim().orEmpty()
    private fun bizObject(txt: String): JSONObject { val o = JSONObject(txt); val d = o.optJSONObject("data"); return d?.optJSONObject("biz_data") ?: d ?: o }
    private fun refreshAccountDetails() {
        val tok = accountToken(); if (tok.isEmpty()) return
        thread {
            runCatching {
                val p = getSharedPreferences(PREFS, MODE_PRIVATE)
                var contact = accountContact(); var name = accountName()
                val (pc, ptxt) = accountHttp("$ACCOUNT_PLATFORM/auth-api/v0/users/current", "GET", null, accountHeaders(tok))
                if (pc in 200..299) {
                    val b = bizObject(ptxt)
                    contact = listOf("mobile_number", "mobile", "email").map { b.optString(it).trim() }.firstOrNull { it.isNotEmpty() && it != "null" } ?: contact
                    val nm = b.optJSONObject("id_profile")?.optString("name")?.trim().orEmpty()
                    if (nm.isNotEmpty() && nm != "null") name = nm
                }
                var balance = accountBalance()
                val (bc, btxt) = accountHttp("$ACCOUNT_PLATFORM/api/v0/users/get_user_summary", "GET", null, accountHeaders(tok))
                if (bc in 200..299) {
                    val b = bizObject(btxt)
                    var total = 0.0; var found = false; var cny = true
                    listOf("normal_wallets", "bonus_wallets").forEach { key ->
                        val arr = b.optJSONArray(key) ?: return@forEach
                        for (i in 0 until arr.length()) { val w = arr.optJSONObject(i) ?: continue; if (w.optString("currency", "CNY") != "CNY") { cny = false }; w.optString("balance").toDoubleOrNull()?.let { total += it; found = true } }
                    }
                    if (found) balance = (if (cny) "¥%.2f" else "$%.2f").format(java.util.Locale.US, total)
                }
                android.util.Log.i("DSH_ACCOUNT", "profile http=$pc balance http=$bc contact=${contact.isNotEmpty()} name=${name.isNotEmpty()} bal=${balance.isNotEmpty()}")
                p.edit().putString("account_contact", contact).putString("account_name", name.ifBlank { contact }).putString("account_balance", balance).putString("account_debug", "p=$pc b=$bc").apply()
                runOnUiThread { if (!isFinishing && !isDestroyed && (page == 7 || drawerOpen)) render() }
            }.onFailure { android.util.Log.w("DSH_ACCOUNT", "refresh details failed: ${it.javaClass.simpleName}: ${it.message}") }
        }
    }
    private fun preferAccount(): Boolean = getSharedPreferences(PREFS, MODE_PRIVATE).getBoolean("use_account", true)
    private fun usingAccount(): Boolean = activeEndpoint == -1 && preferAccount() && accountToken().isNotEmpty()
    private fun apiKeyForCurrent(): String { val ep = endpoints.getOrNull(activeEndpoint); return (ep?.key ?: getSharedPreferences(PREFS, MODE_PRIVATE).getString("key", "") ?: "").trim() }
    // 与官方 packages/account/deepseek-account 一致的凭据选择：已登录账号走账号令牌，其他人使用 API Key
    private fun hasCredential(): Boolean = usingAccount() || apiKeyForCurrent().isNotEmpty()
    private fun sendFromComposer(inp: EditText) {
        val raw = inp.text.toString().trim(); val img = attachedImage
        if (raw.isEmpty() && img == null) return
        if (img == null && handleSlash(raw)) { inp.setText(""); return }
        if (!hasCredential()) {
            val ep = endpoints.getOrNull(activeEndpoint)
            toast(if (ep != null) "服务「${ep.name}」未填写 API Key，请先补充" else "请先登录 DeepSeek 账号，或在设置中填写 API Key")
            page = 7; render(); return
        }
        val prompt = raw.ifBlank { "请描述这张图片。" }
        inp.setText(""); attachedImage = null; sendPrompt(prompt, true, img)
    }
    private fun buildInputBar(): LinearLayout {
        val outer = LinearLayout(this); outer.orientation = LinearLayout.VERTICAL; outer.setPadding(dp(8), dp(2), dp(8), dp(8)); outer.setBackgroundColor(bg)
        val s = cur()
        if (s.msgs.isNotEmpty()) outer.addView(buildSessionStatsRow(s), LinearLayout.LayoutParams(-1, -2))
        val (box, _) = buildOfficialComposer(if (privateMode) "临时对话" else "发消息或按住说话...", 2)
        outer.addView(box, LinearLayout.LayoutParams(-1, -2))
        return outer
    }
    private fun buildSessionStatsRow(s: Session): LinearLayout {
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        row.setPadding(dp(8), dp(1), dp(8), dp(3))
        val rounds = s.msgs.count { it.role == "user" }
        val steps = s.msgs.count { it.role == "assistant" } + s.msgs.sumOf { m -> m.toolTrace.lines().count { it.trimStart().startsWith("•") } }
        val realTok = s.statIn + s.statOut
        val tok = if (realTok > 0) realTok else sessionTokens(s)
        val cacheText = if (s.statIn > 0) "${(s.statCache * 100 / s.statIn).coerceIn(0, 100)}%" else "—"
        val ctxPct = (sessionTokens(s) * 100 / TOKEN_LIMIT).coerceIn(0, 100).toInt()
        row.addView(icon("gauge", 13, muted), LinearLayout.LayoutParams(dp(14), dp(14)))
        row.addView(tv("$rounds 轮 $steps 步", 11f, false, muted).apply { setPadding(dp(4), 0, 0, 0) })
        row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        row.addView(icon("database", 13, muted), LinearLayout.LayoutParams(dp(14), dp(14)))
        row.addView(tv("${fmtTok(tok.toDouble())} tok · 缓存命中 $cacheText", 11f, false, muted).apply { maxLines = 1; setPadding(dp(4), 0, 0, 0) })
        row.addView(MiniRingView(this, ctxPct, accent, stroke, muted), LinearLayout.LayoutParams(dp(30), dp(30)).apply { leftMargin = dp(6) })
        return row
    }
    private fun suggestionBlock(body: LinearLayout, compact: Boolean = false) {
        val hint = if (compact) "试试这样问" else "试试这样问 · 点一下填入输入框"
        body.addView(tv(hint, 11.5f, false, muted).apply { setPadding(dp(4), dp(12), 0, dp(4)) })
        welcomeSuggestions.chunked(2).forEach { pair ->
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL
            pair.forEachIndexed { i, q ->
                val chip = tv(q, 11f, false, text).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(dp(10), dp(6), dp(10), dp(6)); background = round(card, 100, stroke); setOnClickListener { inputBox?.setText(q); inputBox?.setSelection(q.length); toast("已填入输入框，可继续修改") } }
                row.addView(chip, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i == 1) leftMargin = dp(8) })
            }
            if (pair.size == 1) row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f).apply { leftMargin = dp(8) })
            body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(5) })
        }
    }
    private fun quickEntries(body: LinearLayout) {
        val sc = HorizontalScrollView(this); sc.isHorizontalScrollBarEnabled = false; val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(0, 0, dp(14), 0)
        listOf("深度思考" to { autoModel = false; modelIdx = 1; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean("auto_model", false).putInt("model", 1).apply(); toast("已切换为深度思考模型"); render() },
            "智能体" to { page = 9; render() }, "自动化任务" to { page = 2; render() }, "技能中枢" to { page = 4; render() }).forEach { (label, fn) ->
            val chip = tv(label, 11.5f, true, text).apply { setPadding(dp(11), dp(6), dp(11), dp(6)); background = round(card, 100, stroke); setOnClickListener { haptic(it); fn() } }
            row.addView(chip, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) })
        }
        sc.addView(row); body.addView(sc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(9) })
    }
    private fun composerCard(placeholder: String, rows: Int = 3): Pair<LinearLayout, EditText> {
        val composer = LinearLayout(this); composer.orientation = LinearLayout.VERTICAL; composer.setPadding(dp(12), dp(8), dp(10), dp(8)); composer.background = round(card, 22, stroke)
        composer.addView(composerChips(), LinearLayout.LayoutParams(-1, -2))
        attachmentChip()?.let { composer.addView(it, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(4) }) }
        val inp = EditText(this); inputBox = inp; inp.hint = placeholder; inp.textSize = 15f * fontScale; if (fReg != null) inp.typeface = fReg; inp.setTextColor(text); inp.setHintTextColor(muted); inp.background = null; inp.minLines = rows; inp.maxLines = 6; inp.setPadding(dp(2), dp(4), dp(2), dp(4))
        composer.addView(inp, LinearLayout.LayoutParams(-1, -2))
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL
        row.addView(icon("plus", 16, text, soft) { showPlusMenu(it, inp) }, LinearLayout.LayoutParams(dp(33), dp(33)))
        if (privateMode) row.addView(tv("不留历史", 11f, false, muted).apply { setPadding(dp(8), 0, 0, 0) })
        else row.addView(tv("⛨ 自动", 11f, false, muted).apply { setPadding(dp(8), dp(3), dp(8), dp(3)); contentDescription = "访问模式：自动批准，移动端仅对话" })
        row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        row.addView(icon("mic", 17, muted, 0) { askVoice(inp) }, LinearLayout.LayoutParams(dp(33), dp(33)).apply { rightMargin = dp(2) })
        row.addView(icon("sparkle", 15, muted, 0) { pickModel() }, LinearLayout.LayoutParams(dp(30), dp(30)))
        row.addView(icon("send", 16, Color.WHITE, accent) { sendFromComposer(inp) }, LinearLayout.LayoutParams(dp(35), dp(35)).apply { leftMargin = dp(3) })
        composer.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(5) })
        return composer to inp
    }
    private fun showPopover(anchor: View, title: String, items: List<Pair<String, String>>, selected: Int, icons: List<String> = emptyList(), arrowIndex: Int = -1, onPick: (Int) -> Unit) {
        val r = root ?: return; dismissPopover()
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(6), dp(6), dp(6), dp(6)); col.background = round(card, 18, stroke); col.elevation = dp(6).toFloat(); col.outlineProvider = android.view.ViewOutlineProvider.BACKGROUND; col.clipToOutline = false
        if (title.isNotBlank()) col.addView(tv(title, 11f, false, muted).apply { setPadding(dp(10), dp(4), dp(10), dp(4)) })
        items.forEachIndexed { i, (label, right) ->
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(10), dp(10), dp(10), dp(10)); row.background = round(if (i == selected) tint else Color.TRANSPARENT, 12)
            if (i < icons.size) row.addView(icon(icons[i], 16, if (i == selected) accent else muted), LinearLayout.LayoutParams(dp(18), dp(18)).apply { rightMargin = dp(9) })
            row.addView(tv(label, 14f, i == selected, text), LinearLayout.LayoutParams(0, -2, 1f))
            if (right.isNotBlank()) row.addView(tv(right, 12.5f, false, muted).apply { setPadding(0, 0, dp(8), 0) })
            if (arrowIndex == i) row.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(15), dp(15)))
            else if (i == selected) row.addView(icon("check", 15, accent), LinearLayout.LayoutParams(dp(18), dp(18)))
            row.setOnClickListener { haptic(it); dismissPopover(); onPick(i) }
            col.addView(row, LinearLayout.LayoutParams(-1, -2))
        }
        col.measure(View.MeasureSpec.makeMeasureSpec(dp(236), View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED))
        val ph = col.measuredHeight; val loc = IntArray(2); anchor.getLocationInWindow(loc)
        val sw = resources.displayMetrics.widthPixels
        val x = loc[0].coerceAtMost(sw - dp(236) - dp(8)).coerceAtLeast(dp(8))
        var y = loc[1] - ph - dp(8); if (y < sysTop + dp(8)) y = loc[1] + anchor.height + dp(8)
        val overlay = FrameLayout(this); overlay.setBackgroundColor(Color.TRANSPARENT); overlay.setOnClickListener { dismissPopover() }
        overlay.addView(col, FrameLayout.LayoutParams(dp(236), -2, Gravity.TOP or Gravity.START).apply { leftMargin = x; topMargin = y })
        r.addView(overlay, FrameLayout.LayoutParams(-1, -1)); popLayer = overlay
    }
    private fun showPermMenu(anchor: View) {
        showPopover(anchor, "", permNames.map { it to "" }, permPreset, icons = listOf("shield", "edit", "code")) { i ->
            if (i != permPreset) {
                if (i == 2) {
                    AlertDialog.Builder(this).setTitle("使用完全权限？").setMessage("完全权限会允许智能体直接执行文件修改与工具操作，不再逐次请求批准。\n\nAndroid 端仍受应用私有目录沙箱限制，不能浏览系统文件或执行系统终端命令。").setPositiveButton("确认切换") { d, _ -> d.dismiss(); applyPermission(i) }.setNegativeButton("取消", null).show()
                } else applyPermission(i)
            }
        }
    }
    private fun applyPermission(i: Int) {
        val old = permPreset; val target = i.coerceIn(0, 2)
        permPreset = target; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putInt("perm_preset", permPreset).apply(); render()
        if (!usingAccount()) { toast("权限模式：${permNames[target]}"); return }
        val s = cur(); val custom = getSharedPreferences(PREFS, MODE_PRIVATE).getString("custom", "")?.trim().orEmpty(); val model = if (custom.isNotEmpty()) custom else effectiveModel("")
        toast("正在切换权限模式…")
        thread {
            val ok = DshRuntime.setPermission(applicationContext, s.id, "deepseek-account", model, "", permIds[target])
            runOnUiThread {
                if (!ok) { permPreset = old; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putInt("perm_preset", old).apply(); toast("权限模式切换失败：" + DshRuntime.lastError.take(100)); if (!isFinishing && !isDestroyed) render() }
                else toast("权限模式：${permNames[target]}")
            }
        }
    }
    private fun showEffortMenu(anchor: View) {
        val names = listOf("Low", "High", "Max")
        showPopover(anchor, "推理等级（写入系统提示词）", names.map { it to "" }, effortKeys.indexOf(reasoningEffort)) { i -> reasoningEffort = effortKeys[i]; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("reasoning_effort", reasoningEffort).apply(); render() }
    }
    private fun showModelMenu(anchor: View) {
        val s = cur()
        val items = if (s.isPrivate) listOf("模型" to modelLabel(), "推理等级" to effortLabel()) else listOf("模型" to modelLabel(), "推理等级" to effortLabel(), "智能体团队协作" to if (s.teamEnabled) "开启" else "关闭")
        showPopover(anchor, "", items, -1, arrowIndex = if (s.isPrivate) -1 else 2) { i -> if (i == 0) pickModel() else if (i == 1) showEffortMenu(anchor) else showTeamPane(anchor) }
    }
    private fun showTeamPane(anchor: View) {
        val r = root ?: return; dismissPopover(); val s = cur()
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(16), dp(16), dp(14), dp(16)); col.background = round(card, 18, stroke); col.elevation = dp(6).toFloat(); col.outlineProvider = android.view.ViewOutlineProvider.BACKGROUND; col.clipToOutline = false
        col.addView(tv("智能体团队协作", 15f, true, text))
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(0, dp(14), 0, dp(4))
        row.addView(tv("开启智能体团队协作", 14f, false, text), LinearLayout.LayoutParams(0, -2, 1f))
        val sw = Switch(this); sw.isChecked = s.teamEnabled; sw.isEnabled = !sending; sw.buttonTintList = ColorStateList.valueOf(accent)
        sw.setOnCheckedChangeListener { _, checked ->
            if (checked) { dismissPopover(); applyTeamMode(s, true) }
            else if (s.msgs.any { it.role == "assistant" }) { dismissPopover(); confirmDisableTeam(s) }
            else { dismissPopover(); applyTeamMode(s, false) }
        }
        row.addView(sw); col.addView(row)
        col.addView(tv("通过共享任务板协调多个智能体的分工与进度，复杂任务表现更佳，token 开销也相应更高。", 12.5f, false, muted).apply { setLineSpacing(dp(3).toFloat(), 1f) })
        val w = dp(300); col.measure(View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED))
        val ph = col.measuredHeight; val loc = IntArray(2); anchor.getLocationInWindow(loc); val swPix = resources.displayMetrics.widthPixels
        val x = (loc[0] + anchor.width - w).coerceAtMost(swPix - w - dp(8)).coerceAtLeast(dp(8))
        var y = loc[1] - ph - dp(8); if (y < sysTop + dp(8)) y = loc[1] + anchor.height + dp(8)
        val overlay = FrameLayout(this); overlay.setBackgroundColor(Color.TRANSPARENT); overlay.setOnClickListener { dismissPopover() }
        overlay.addView(col, FrameLayout.LayoutParams(w, -2, Gravity.TOP or Gravity.START).apply { leftMargin = x; topMargin = y })
        r.addView(overlay, FrameLayout.LayoutParams(-1, -1)); popLayer = overlay
    }
    private fun confirmDisableTeam(s: Session) {
        AlertDialog.Builder(this).setTitle("确认关闭智能体团队协作？").setMessage("关闭后将停用共享任务板与团队协作工具；已保存的任务记录和子智能体不会被删除。").setPositiveButton("关闭") { d, _ -> d.dismiss(); applyTeamMode(s, false) }.setNegativeButton("取消", null).show()
    }
    private fun applyTeamMode(s: Session, enabled: Boolean) {
        if (!usingAccount()) { toast("需要 DeepSeek 账号（官方运行时）才可使用智能体团队协作"); if (!isFinishing && !isDestroyed) render(); return }
        s.teamEnabled = enabled; saveAll(); render()
        val custom = getSharedPreferences(PREFS, MODE_PRIVATE).getString("custom", "")?.trim().orEmpty(); val model = if (custom.isNotEmpty()) custom else effectiveModel("")
        toast(if (enabled) "正在开启智能体团队协作…" else "正在关闭智能体团队协作…")
        thread {
            val ok = DshRuntime.setTeam(applicationContext, s.id, "deepseek-account", model, "", enabled)
            runOnUiThread {
                if (!ok) { s.teamEnabled = !enabled; saveAll(); toast("无法确认智能体团队协作设置已保存，请重试：" + DshRuntime.lastError.take(120)) }
                else toast(if (enabled) "智能体团队协作已开启" else "智能体团队协作已关闭")
                if (!isFinishing && !isDestroyed) render()
            }
        }
    }
    private fun buildOfficialComposer(hint: String, rows: Int): Pair<LinearLayout, EditText> {
        val wrap = LinearLayout(this); wrap.orientation = LinearLayout.VERTICAL
        // 顶部能力胶囊：访问模式 + 模型/推理等级（与官方移动端输入区上方的胶囊排布一致）
        val util = LinearLayout(this); util.orientation = LinearLayout.HORIZONTAL; util.gravity = Gravity.CENTER_VERTICAL; util.setPadding(dp(4), 0, dp(4), dp(6))
        val perm = LinearLayout(this); perm.orientation = LinearLayout.HORIZONTAL; perm.gravity = Gravity.CENTER_VERTICAL; perm.setPadding(dp(11), 0, dp(13), 0); perm.background = round(card, 100, stroke); perm.contentDescription = "访问模式：${permNames[permPreset]}"
        perm.addView(icon("shield", 17, text)); perm.addView(tv(permNames[permPreset], 12f, true, muted).apply { setPadding(dp(5), 0, 0, 0); includeFontPadding = false })
        perm.setOnClickListener { haptic(it); showPermMenu(it) }
        util.addView(perm, LinearLayout.LayoutParams(-2, dp(38)))
        val gear = LinearLayout(this); gear.orientation = LinearLayout.HORIZONTAL; gear.gravity = Gravity.CENTER_VERTICAL; gear.setPadding(dp(11), 0, dp(9), 0); gear.background = round(card, 100, stroke); gear.contentDescription = "模型与推理等级"
        gear.addView(icon("settings", 19, muted)); gear.addView(icon("chevronDown", 12, muted), LinearLayout.LayoutParams(dp(15), dp(15)).apply { leftMargin = dp(3) })
        gear.setOnClickListener { haptic(it); showModelMenu(it) }
        util.addView(gear, LinearLayout.LayoutParams(-2, dp(38)).apply { leftMargin = dp(8) })
        wrap.addView(util, LinearLayout.LayoutParams(-1, -2))

        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.setPadding(dp(12), dp(8), dp(10), dp(8)); box.background = round(card, 27, stroke)
        val attChip = attachmentChip(); if (attChip != null) box.addView(attChip, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(4) })
        val inputRow = LinearLayout(this); inputRow.orientation = LinearLayout.HORIZONTAL; inputRow.gravity = Gravity.CENTER_VERTICAL
        val cam = icon("camera", 24, text) { haptic(it); launchCamera(true) }
        cam.contentDescription = "拍照"
        inputRow.addView(cam, LinearLayout.LayoutParams(dp(38), dp(38)))
        val inp = EditText(this); inputBox = inp; inp.hint = hint; inp.isEnabled = !sending; inp.textSize = 15.5f * fontScale; if (fReg != null) inp.typeface = fReg; inp.setTextColor(text); inp.setHintTextColor(muted); inp.background = null; inp.minLines = rows; inp.maxLines = 7; inp.setPadding(dp(2), dp(6), dp(6), dp(6))
        inputRow.addView(inp, LinearLayout.LayoutParams(0, -2, 1f))
        box.addView(inputRow, LinearLayout.LayoutParams(-1, -2))

        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.END or Gravity.CENTER_VERTICAL; row.setPadding(0, dp(4), 0, 0)
        val actions = LinearLayout(this); actions.orientation = LinearLayout.HORIZONTAL; actions.gravity = Gravity.CENTER_VERTICAL
        val outlineStroke = (1.4f * resources.displayMetrics.density + .5f).toInt().coerceAtLeast(1)
        fun outlineBtn(name: String, desc: String, fn: ((View) -> Unit)?): FrameLayout {
            val f = FrameLayout(this); val g = android.graphics.drawable.GradientDrawable(); g.shape = android.graphics.drawable.GradientDrawable.OVAL; g.setColor(card); g.setStroke(outlineStroke, stroke); f.background = g
            val iv = GlyphView(this, name, text, 0); iv.layoutParams = FrameLayout.LayoutParams(dp(21), dp(21), Gravity.CENTER); f.addView(iv)
            f.contentDescription = desc; if (fn != null) f.setOnClickListener { haptic(it); fn(it) }
            return f
        }
        fun addRight(v: View, w: Int, h: Int = 42, left: Int = 8) { actions.addView(v, LinearLayout.LayoutParams(dp(w), dp(h)).apply { leftMargin = if (actions.childCount == 0) 0 else dp(left) }) }
        fun rebuildActions() {
            actions.removeAllViews()
            if (sending) {
                addRight(outlineBtn("voice", "语音输入") { toast("正在生成中，请先停止当前任务") }, 42)
                addRight(outlineBtn("stop", "停止生成") { cancelGeneration() }, 42)
            } else {
                val hasInput = inp.text.toString().isNotBlank() || attachedImage != null
                if (hasInput) {
                    addRight(outlineBtn("plus", "更多输入选项") { v -> showPlusMenu(v, inp) }, 42)
                    val sendWrap = FrameLayout(this); val sg = android.graphics.drawable.GradientDrawable(); sg.shape = android.graphics.drawable.GradientDrawable.RECTANGLE; sg.cornerRadius = dp(21).toFloat(); sg.setColor(Color.parseColor("#0266FF")); sendWrap.background = sg; sendWrap.contentDescription = "发送"
                    val arrow = GlyphView(this, "send", Color.WHITE, 0); arrow.layoutParams = FrameLayout.LayoutParams(dp(21), dp(21), Gravity.CENTER); sendWrap.addView(arrow)
                    sendWrap.setOnClickListener { haptic(it); sendFromComposer(inp) }
                    addRight(sendWrap, 58)
                } else {
                    addRight(outlineBtn("voice", "语音输入") { askVoice(inp) }, 42)
                    addRight(outlineBtn("plus", "更多输入选项") { v -> showPlusMenu(v, inp) }, 42)
                }
            }
        }
        inp.addTextChangedListener(object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: android.text.Editable?) { rebuildActions() }
        })
        rebuildActions()
        row.addView(actions, LinearLayout.LayoutParams(-2, -2))
        box.addView(row, LinearLayout.LayoutParams(-1, -2))
        wrap.addView(box, LinearLayout.LayoutParams(-1, -2))
        return wrap to inp
    }
    private fun renderChat(body: LinearLayout) {
        val s = cur()
        if (chatTab == 1 && !s.isPrivate) { renderTrace(body, s); return }
        if (s.msgs.isEmpty()) {
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER; col.setPadding(dp(6), dp(14), dp(6), dp(6))
            if (s.isPrivate) {
                col.addView(icon("private", 46, muted, soft), LinearLayout.LayoutParams(dp(72), dp(72)))
                col.addView(tv("私密聊天", 20f, true, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(12), 0, 0) })
                col.addView(tv("此聊天只保存在本次运行的内存中，退出立即销毁；内容仍会发送到你配置的模型接口。", 12.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(dp(20), dp(8), dp(20), 0) })
                val (composer, _) = buildOfficialComposer("临时对话", 2)
                col.addView(composer, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) })
                col.addView(tv("退出后本次私密对话立即销毁", 11f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) })
                body.addView(col, LinearLayout.LayoutParams(-1, -2)); suggestionBlock(body, true); return
            }
            col.setPadding(dp(6), dp(64), dp(6), dp(8))
            val logo = LinearLayout(this); logo.orientation = LinearLayout.HORIZONTAL; logo.gravity = Gravity.CENTER_VERTICAL
            logo.addView(WhaleView(this, muted, bg), LinearLayout.LayoutParams(dp(42), dp(35)))
            logo.addView(tv("探索未至之境", 23f, true, text).apply { setPadding(dp(6), 0, dp(8), 0); isSingleLine = true; includeFontPadding = false }, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.CENTER_VERTICAL })
            logo.addView(tv("预览版", 11f, true, accent).apply { setPadding(dp(9), dp(4), dp(9), dp(4)); background = round(soft, 100) }, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.CENTER_VERTICAL })
            col.addView(logo, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.CENTER_HORIZONTAL })
            if (s.agentName.isNotBlank()) {
                val ar = LinearLayout(this); ar.orientation = LinearLayout.HORIZONTAL; ar.gravity = Gravity.CENTER_VERTICAL; ar.setPadding(dp(12), dp(6), dp(8), dp(6)); ar.background = round(soft, 100)
                ar.addView(tv("智能体：${s.agentName}", 12f, true, accent), LinearLayout.LayoutParams(0, -2, 1f))
                ar.addView(tv("切换", 11.5f, true, accent).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { page = 9; render() } })
                ar.addView(tv("停用", 11.5f, true, muted).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); setOnClickListener { s.agentName = ""; s.agentPrompt = ""; saveAll(); render(); toast("已停用当前会话的智能体设定") } })
                col.addView(ar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
            }
            val (composer, _) = buildOfficialComposer("发消息或按住说话...", 2)
            col.addView(composer, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
            body.addView(col, LinearLayout.LayoutParams(-1, -2))
            return
        }
        actionRows.clear()
        s.msgs.forEachIndexed { idx, m ->
            if (m.role == "user") {
                val bubble = LinearLayout(this); bubble.orientation = LinearLayout.VERTICAL; bubble.setPadding(dp(11), dp(8), dp(11), dp(8)); bubble.background = round(soft, 18)
                if (m.image.isNotBlank() && File(m.image).exists()) bubble.addView(thumbView(m.image, 170), LinearLayout.LayoutParams(dp(170), dp(170)).apply { bottomMargin = if (m.content.isNotBlank()) dp(8) else 0 })
                if (m.content.isNotBlank()) bubble.addView(tv(m.content, 14.5f, false, text))
                val row = LinearLayout(this); row.gravity = Gravity.END; row.addView(bubble, LinearLayout.LayoutParams(-2, -2).apply { if (m.content.length > 26 || m.image.isNotBlank()) width = (resources.displayMetrics.widthPixels * 0.78f).toInt() })
                body.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
                return@forEachIndexed
            }
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(4), dp(8), dp(4), dp(4))
            if (m.reasoning.isNotBlank()) {
                val key = "${s.id}:${idx}"; val open = expanded.contains(key)
                val rc = LinearLayout(this); rc.orientation = LinearLayout.VERTICAL; rc.setPadding(dp(12), dp(10), dp(12), dp(10)); rc.background = round(card, 16, stroke)
                val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
                head.addView(tv("✦ 已完成分析 · ${estTokens(m.reasoning)} tokens", 12f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); head.addView(tv(if (open) "▴" else "▾", 13f, true, muted)); rc.addView(head)
                if (open) rc.addView(tv(m.reasoning, 12.5f, false, muted).apply { setPadding(0, dp(8), 0, 0) })
                rc.setOnClickListener { if (open) expanded.remove(key) else expanded.add(key); render() }; col.addView(rc, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) })
            }
            if (m.toolTrace.isNotBlank()) {
                val tc = cardView(12); tc.background = round(tint, 14, stroke)
                tc.addView(tv("🔧 已执行本机插件工具", 11.5f, true, muted))
                tc.addView(tv(m.toolTrace, 12f, false, text).apply { setPadding(0, dp(6), 0, 0); setTextIsSelectable(true) })
                col.addView(tc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4); bottomMargin = dp(4) })
            }
            val mKey = "${s.id}:$idx"
            val toggleActions = View.OnClickListener {
                haptic(it); actionKey = if (actionKey == mKey) "" else mKey
                actionRows.forEach { (k, rv) ->
                    rv.visibility = if (k == actionKey) View.VISIBLE else View.GONE
                    if (k == actionKey) rv.post { rv.requestRectangleOnScreen(android.graphics.Rect(0, 0, rv.width, rv.height), true) }
                }
            }
            if (m.content.isNotBlank()) {
                val c = cardView(12); c.background = round(card, 16, stroke)
                val t = tv(m.content, 14.5f, false, text); t.setTextIsSelectable(true); c.addView(t)
                if (sending && idx == s.msgs.lastIndex && (m.content == "正在思考…" || m.content.startsWith("正在调用工具"))) { c.addView(tv("生成中… 点击输入栏右侧 ■ 可停止", 11f, false, muted).apply { setPadding(0, dp(6), 0, 0) }) }
                if (s.isPrivate && m.content.isNotBlank() && m.content != "正在思考…") c.addView(tv("私密回复 · 不写入历史", 10.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) })
                if (!sending) { c.setOnClickListener(toggleActions); t.setOnClickListener(toggleActions) }
                col.addView(c, LinearLayout.LayoutParams(-1, -2))
            }
            if (m.errorCode.isNotEmpty() || m.errorMsg.isNotEmpty()) {
                val c = cardView(12); c.background = round(Color.parseColor(if (dark) "#3A1D20" else "#FFF1F1"), 14, Color.parseColor("#E5484D"))
                c.addView(tv("● 本轮运行失败  ${m.errorMsg}", 12.5f, true, Color.parseColor("#E5484D")))
                if (!sending) c.setOnClickListener(toggleActions)
                col.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
            }
            if (m.content.isNotBlank() || m.errorCode.isNotEmpty()) {
                val tsv = HorizontalScrollView(this); tsv.isHorizontalScrollBarEnabled = false
                tsv.visibility = if (actionKey == mKey) View.VISIBLE else View.GONE
                val tools = LinearLayout(this); tools.orientation = LinearLayout.HORIZONTAL; tools.gravity = Gravity.CENTER_VERTICAL; tools.setPadding(dp(2), dp(4), dp(2), 0)
                fun tool(label: String, sel: Boolean = false, act: () -> Unit): TextView = tv(label, 12f, sel, if (sel) accent else muted).apply { setPadding(dp(9), dp(5), dp(9), dp(5)); setOnClickListener { haptic(it); act() } }
                tools.addView(tool("复制") { copyText(m.content) })
                tools.addView(tool("重新生成") { regenerate() })
                tools.addView(tool("分享") { markShared(s); shareText(m.content) })
                tools.addView(tool(if (speakingKey == "${s.id}:${idx}") "停止朗读" else "朗读") { toggleSpeak("${s.id}:${idx}", m.content) })
                tsv.addView(tools); col.addView(tsv, LinearLayout.LayoutParams(-1, -2))
                actionRows[mKey] = tsv
            }
            if (m.role == "assistant" && m.content.isNotBlank() && m.errorCode.isEmpty() && idx == s.msgs.lastIndex && !sending) {
                val fRow = LinearLayout(this); fRow.orientation = LinearLayout.HORIZONTAL; fRow.setPadding(dp(2), dp(2), dp(2), dp(4))
                listOf("继续展开", "给一个具体例子", "总结成要点").forEachIndexed { fi, q ->
                    val chip = tv("↳ $q", 11.5f, true, accent).apply { maxLines = 1; setPadding(dp(10), dp(6), dp(10), dp(6)); background = round(card, 100, stroke); setOnClickListener { haptic(it); sendPrompt("请$q。") } }
                    fRow.addView(chip, LinearLayout.LayoutParams(-2, -2).apply { if (fi > 0) leftMargin = dp(6) })
                }
                val fsv = HorizontalScrollView(this); fsv.isHorizontalScrollBarEnabled = false; fsv.addView(fRow); col.addView(fsv, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
            }
            body.addView(col, LinearLayout.LayoutParams(-1, -2))
        }
    }
    private fun renderTrace(body: LinearLayout, s: Session) {
        val c = cardView(); c.addView(tv("执行轨迹", 16f, true)); c.addView(tv("会话 ${s.id.take(8)} · 每轮的用户输入、分析、工具与输出会在此按时间线展示。", 12f, false, muted).apply { setPadding(0, dp(6), 0, 0) })
        body.addView(c)
        if (s.msgs.isEmpty()) { val e = cardView(); e.addView(tv("暂无轨迹记录，发送消息后生成。", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        s.msgs.forEachIndexed { i, m ->
            val c2 = cardView(12); c2.background = round(card, 16, stroke)
            val head = "STEP ${i + 1} · ${if (m.role == "user") "用户输入" else "模型响应"} · ${dfmt("HH:mm:ss", m.ts)}"
            c2.addView(tv(head, 11f, true, accent))
            val preview = (if (m.role == "assistant") (if (m.reasoning.isNotBlank()) "分析：${m.reasoning.take(120)}…\n" else "") + m.content else m.content).ifBlank { m.errorMsg }
            c2.addView(tv(preview, 12.5f, false, if (m.errorCode.isNotEmpty()) Color.parseColor("#E5484D") else text).apply { setPadding(0, dp(5), 0, 0) })
            c2.addView(tv("tokens ≈ ${estTokens(m.content) + estTokens(m.reasoning)}", 10.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) })
            body.addView(c2, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        }
    }
    private fun pickChoice(title: String, items: List<String>, current: String, cb: (String) -> Unit) { AlertDialog.Builder(this@MainActivity).setTitle(title).setItems(items.toTypedArray()) { _, i -> cb(items[i]) }.setNegativeButton("取消", null).show() }
    private fun m3Switch(on: Boolean, cb: (Boolean) -> Unit): FrameLayout {
        val f = FrameLayout(this)
        val track = View(this); track.background = round(if (on) accent else (if (dark) Color.parseColor("#2E323C") else Color.parseColor("#E1E5EE")), 100, if (on) accent else stroke)
        f.addView(track, FrameLayout.LayoutParams(dp(40), dp(24), Gravity.CENTER_VERTICAL))
        val thumb = View(this); thumb.background = round(Color.WHITE, 100); thumb.elevation = dp(1).toFloat()
        val lp = FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER_VERTICAL); lp.leftMargin = if (on) dp(19) else dp(3); f.addView(thumb, lp)
        f.layoutParams = LinearLayout.LayoutParams(dp(46), dp(38))
        f.contentDescription = if (on) "已开启" else "已关闭"
        f.setOnClickListener { v -> haptic(v); cb(!on) }
        return f
    }
    private fun pluginGlyph(name: String): String = when {
        name.contains("时间线") -> "clock"; name.contains("搜索") -> "search"; name.contains("终端") -> "code"; name.contains("语音输入") -> "mic"; name.contains("朗读") -> "speaker"
        name.contains("索引") || name.contains("连接器") || name.contains("主机") -> "grid"; name.contains("授权") -> "private"; name.contains("翻译") || name.contains("标题") -> "edit"; name.contains("徽章") -> "star"
        name.contains("分享") -> "send"; name.contains("开发者") -> "chart"; name.contains("续跑") -> "shuffle"; name.contains("Office") || name.contains("文档") -> "image"; name.contains("工作树") || name.contains("变更") -> "edit"; else -> "sparkle"
    }
    private fun pluginRow(key: String, name: String, desc: String, pkg: String, exp: Boolean = false, toggle: Boolean = true): LinearLayout {
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(11), dp(7), dp(8), dp(7))
        row.addView(icon(pluginGlyph(name), 15, text, tint), LinearLayout.LayoutParams(dp(30), dp(30)))
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(10), 0, dp(6), 0)
        col.addView(tv(name, 13.5f, true, text).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
        col.addView(tv(desc, 11f, false, muted).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(1), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (toggle) row.addView(m3Switch(pluginCfg.contains(key)) { on -> if (on) pluginCfg.add(key) else pluginCfg.remove(key); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("plugin_cfg", pluginCfg).apply(); render() })
        else row.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(18), dp(18)).apply { rightMargin = dp(4) })
        row.setOnClickListener { haptic(it); pluginDetail(name, desc, pkg) }
        return row
    }
    private fun sectionLabel(body: LinearLayout, title: String, sub: String = "") {
        val h = LinearLayout(this); h.orientation = LinearLayout.VERTICAL; h.setPadding(dp(3), dp(8), dp(4), dp(4))
        h.addView(tv(title, 12f, true, muted)); if (sub.isNotBlank()) h.addView(tv(sub, 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0) })
        body.addView(h, LinearLayout.LayoutParams(-1, -2))
    }
    private fun pluginGroupCard(rows: List<Triple<String, String, String>>, keyPrefix: String, exp: Boolean = false, allowToggle: ((String) -> Boolean)? = null): LinearLayout {
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.background = round(card, 16, stroke)
        rows.forEachIndexed { i, (n, d, pkg) ->
            box.addView(pluginRow("$keyPrefix:$n", n, d, pkg, exp, allowToggle?.invoke(n) ?: false))
            if (i < rows.size - 1) { val line = View(this); line.setBackgroundColor(stroke); box.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(53), 0, dp(10), 0) }) }
        }
        return box
    }
    private fun pluginDetail(name: String, desc: String, pkg: String = "") {
        val cmd = if (pkg.isNotBlank()) "\n\n桌面端安装/启用命令：\ndsh plugin --profile web add $pkg" else ""
        AlertDialog.Builder(this@MainActivity).setTitle(name).setMessage("$desc$cmd\n\n说明：条目来自 DeepSeek Harness 官方仓库 deepseek-ai/deepseek-harness 的真实组合包清单。Android 端没有本地 Node/pnpm 插件运行时，不能在本机安装或执行；完整能力需在 Windows / Ubuntu 桌面端使用。想浏览社区开源插件请进入「社区插件市场」。").setPositiveButton("知道了", null).setNeutralButton("复制包名") { _, _ -> if (pkg.isNotBlank()) { copyText(pkg); toast("已复制包名") } }.show()
    }
    private fun showPluginPlusMenu(anchor: View) {
        val pm = PopupMenu(this, anchor); pm.menu.add("＋ 浏览社区插件市场"); pm.menu.add("从本地 .tgz 安装"); pm.menu.add("创建你的插件"); pm.menu.add("刷新")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "＋ 浏览社区插件市场" -> { pluginMarketOpen = true; render() }; "从本地 .tgz 安装" -> AlertDialog.Builder(this@MainActivity).setTitle("从本地 .tgz 安装").setMessage("桌面端命令：\ndsh plugin --profile web add ./your-plugin.tgz\n\nAndroid 端暂不执行桌面进程，可在「插件市场」搜索后复制安装命令。").setPositiveButton("打开插件市场") { _, _ -> pluginMarketOpen = true; render() }.setNegativeButton("关闭", null).show(); "创建你的插件" -> showCreatePlugin(); else -> { pluginMarketItems = ArrayList(); pluginMarketErr = ""; toast("已重置插件市场，下次进入会重新拉取真实索引"); render() } }; true }; pm.show()
    }
    private fun renderPlugins(body: LinearLayout) {
        sectionLabel(body, "本机插件 · 可执行（${enabledNativePlugins().size}/${NATIVE_PLUGINS.size} 已启用）", "启用后会随请求把工具定义发给模型，模型按需调用；关闭后不发送也不执行。")
        val box = LinearLayout(this); box.orientation = LinearLayout.VERTICAL; box.background = round(card, 16, stroke)
        NATIVE_PLUGINS.forEachIndexed { i, pl ->
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(11), dp(8), dp(8), dp(8))
            row.addView(icon(pl.icon, 15, accent, soft), LinearLayout.LayoutParams(dp(34), dp(34)))
            val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(10), 0, dp(6), 0)
            col.addView(tv(pl.name, 13.5f, true, text)); col.addView(tv(pl.desc, 11f, false, muted).apply { setPadding(0, dp(2), 0, 0); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
            col.addView(tv("工具名：${pl.toolName}", 10f, false, accent).apply { setPadding(0, dp(2), 0, 0) })
            row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(m3Switch(pluginCfg.contains(pl.id)) { on ->
                if (on) pluginCfg.add(pl.id) else pluginCfg.remove(pl.id)
                getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("plugin_cfg", pluginCfg).apply()
                toast(if (on) "已启用 ${pl.name}" else "已关闭 ${pl.name}"); render()
            })
            row.setOnClickListener { pluginDetail(pl.name, pl.desc + "\n\n这是 Android 本机直接执行的插件工具（不是桌面端 Node 插件）。", "") }
            box.addView(row)
            if (i < NATIVE_PLUGINS.size - 1) { val ln = View(this); ln.setBackgroundColor(stroke); box.addView(ln, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(55), 0, dp(10), 0) }) }
        }
        body.addView(box, LinearLayout.LayoutParams(-1, -2))
        body.addView(tv("说明：工具调用会在回复下方留下真实执行记录；联网搜索/网页读取结果取决于手机当前网络。", 10.5f, false, muted).apply { setPadding(dp(3), dp(7), dp(3), dp(2)) })
        // 社区市场（真实 format 1 索引，只读目录）
        val marketCard = cardView(11); marketCard.background = round(card, 16, stroke)
        val mr = LinearLayout(this); mr.orientation = LinearLayout.HORIZONTAL; mr.gravity = Gravity.CENTER_VERTICAL
        mr.addView(icon("grid", 15, text, tint), LinearLayout.LayoutParams(dp(30), dp(30)))
        val mc = LinearLayout(this); mc.orientation = LinearLayout.VERTICAL; mc.setPadding(dp(9), 0, 0, 0)
        mc.addView(tv("社区插件市场 · awesome-dsh-plugin", 13.5f, true, text)); mc.addView(tv("真实社区索引（目录参考，非 Android 可执行插件）", 11f, false, muted).apply { setPadding(0, dp(2), 0, 0) })
        mr.addView(mc, LinearLayout.LayoutParams(0, -2, 1f)); mr.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(17), dp(17))); marketCard.addView(mr)
        marketCard.setOnClickListener { haptic(it); pluginMarketOpen = true; render() }; body.addView(marketCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 桌面端官方清单（只读，避免看起来像已安装）
        val desktopCard = cardView(11)
        val dr = LinearLayout(this); dr.orientation = LinearLayout.HORIZONTAL; dr.gravity = Gravity.CENTER_VERTICAL
        dr.addView(icon("settings", 15, text, tint), LinearLayout.LayoutParams(dp(30), dp(30)))
        val dc = LinearLayout(this); dc.orientation = LinearLayout.VERTICAL; dc.setPadding(dp(9), 0, 0, 0)
        dc.addView(tv("官方桌面端插件清单 · ${PLG_OFFICIAL.size + PLG_CONNECTORS.size + PLG_ONDEMAND.size} 项", 13f, true, text)); dc.addView(tv("Windows / Ubuntu 的 Node 插件，Android 不执行；点开仅查看包名/说明并复制命令", 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0); maxLines = 2 })
        dr.addView(dc, LinearLayout.LayoutParams(0, -2, 1f)); dr.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(17), dp(17))); desktopCard.addView(dr)
        val allDesk = PLG_OFFICIAL + PLG_CONNECTORS + PLG_ONDEMAND
        desktopCard.setOnClickListener {
            haptic(it)
            AlertDialog.Builder(this@MainActivity).setTitle("官方桌面端插件清单（只读）").setItems(allDesk.map { it.first }.toTypedArray()) { _, i -> val t = allDesk[i]; pluginDetail(t.first, t.second, t.third) }.setNegativeButton("关闭", null).show()
        }
        body.addView(desktopCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
    }
    private fun renderPluginsLegacy(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(2), dp(2), dp(2), dp(4))
        val hc = LinearLayout(this); hc.orientation = LinearLayout.VERTICAL
        hc.addView(tv("官方组合包 · deepseek-ai/deepseek-harness", 11f, false, muted).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }); head.addView(hc, LinearLayout.LayoutParams(0, -2, 1f))
        val plus = tv("＋ 安装 ▾", 11.5f, true, Color.WHITE).apply { isSingleLine = true; includeFontPadding = false; setPadding(dp(11), dp(6), dp(11), dp(6)); background = round(accent, 100); setOnClickListener { showPluginPlusMenu(it) } }
        head.addView(plus, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); body.addView(head, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
        // 社区插件市场入口（真实 format 1 索引）
        val marketCard = cardView(11); marketCard.background = round(card, 16, stroke)
        val mr = LinearLayout(this); mr.orientation = LinearLayout.HORIZONTAL; mr.gravity = Gravity.CENTER_VERTICAL
        mr.addView(icon("grid", 15, text, tint), LinearLayout.LayoutParams(dp(30), dp(30)))
        val mc = LinearLayout(this); mc.orientation = LinearLayout.VERTICAL; mc.setPadding(dp(9), 0, 0, 0)
        mc.addView(tv("社区插件市场 · awesome-dsh-plugin", 13.5f, true, text)); mc.addView(tv("官方 format 1 索引 · 8980 个真实社区插件 · GitHub / npm 来源", 11f, false, muted).apply { setPadding(0, dp(2), 0, 0) })
        mr.addView(mc, LinearLayout.LayoutParams(0, -2, 1f)); mr.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(17), dp(17))); marketCard.addView(mr)
        marketCard.setOnClickListener { haptic(it); pluginMarketOpen = true; render() }; body.addView(marketCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
        sectionLabel(body, "官方可选组合包 · ${PLG_OFFICIAL.size}", "随桌面端安装、默认关闭；点按查看包名与桌面端启用命令（Android 不执行插件进程）")
        body.addView(pluginGroupCard(PLG_OFFICIAL, "o"))
        sectionLabel(body, "官方连接器 · ${PLG_CONNECTORS.size}", "按需安装：飞书 / 企微 / 钉钉 / 腾讯会议 / Notion / 腾讯文档 / Linear")
        body.addView(pluginGroupCard(PLG_CONNECTORS, "c"))
        sectionLabel(body, "官方按需子智能体 · ${PLG_ONDEMAND.size}", "通过普通组合包安装器按需安装")
        body.addView(pluginGroupCard(PLG_ONDEMAND, "d"))
        body.addView(tv("以上清单逐条取自官方仓库 packages/util/official-bundles 与各包 locale/zh.json，不是自造条目；Android 仅展示与复制命令，真正安装请在桌面端执行。", 10.5f, false, muted).apply { setPadding(dp(3), dp(10), dp(3), 0) })
    }
    private fun fmtK(v: Int): String = if (v >= 10000) "%.1fw".format(v / 10000.0) else if (v >= 1000) "%.1fk".format(v / 1000.0) else "$v"
    private fun renderPluginMarket(body: LinearLayout) {
        val c = cardView(11); c.background = round(soft, 16, soft)
        val ch = LinearLayout(this); ch.orientation = LinearLayout.HORIZONTAL; ch.gravity = Gravity.CENTER_VERTICAL
        val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv("Awesome DSH Plugin 插件精选", 13.5f, true, accent)); cc.addView(tv("数据源 awesome-dsh-plugin.com/index.json · 官方 format 1 社区索引", 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0) }); ch.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
        ch.addView(tv("刷新", 11.5f, true, accent).apply { setPadding(dp(8), dp(5), dp(8), dp(5)); background = round(card, 100, stroke); setOnClickListener { pluginMarketItems = ArrayList(); pluginMarketErr = ""; pluginMarketCat = "全部"; pluginMarketShown = 30; fetchPluginMarket() } }); c.addView(ch)
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.background = round(card, 100, stroke); row.setPadding(dp(11), dp(1), dp(6), dp(1))
        row.addView(icon("search", 14, muted), LinearLayout.LayoutParams(dp(18), dp(18)))
        val q = edit("搜索 8980 个插件：记忆、侧边栏、主题…", pluginMarketQuery); q.background = null; q.minHeight = dp(30); q.setPadding(dp(6), dp(5), dp(6), dp(5)); q.setTextSize(12.5f * fontScale); q.setOnEditorActionListener { _, _, _ -> pluginMarketQuery = q.text.toString().trim(); pluginMarketShown = 30; render(); true }; row.addView(q, LinearLayout.LayoutParams(0, -2, 1f)); row.addView(tv("搜索", 12f, true, accent).apply { setPadding(dp(8), dp(6), dp(8), dp(6)); setOnClickListener { pluginMarketQuery = q.text.toString().trim(); pluginMarketShown = 30; render() } }); c.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(7) }); body.addView(c, LinearLayout.LayoutParams(-1, -2))
        if (pluginMarketLoading) { val l = LinearLayout(this); l.orientation = LinearLayout.HORIZONTAL; l.gravity = Gravity.CENTER_VERTICAL; l.setPadding(dp(6), dp(12), dp(6), dp(4)); l.addView(android.widget.ProgressBar(this).apply { isIndeterminate = true }, LinearLayout.LayoutParams(dp(16), dp(16))); l.addView(tv("正在拉取 awesome-dsh-plugin 真实索引（约 9000 条）…", 12f, false, muted).apply { setPadding(dp(8), 0, 0, 0) }); body.addView(l) }
        if (pluginMarketErr.isNotEmpty()) { val l = cardView(11); l.addView(tv("加载失败：${pluginMarketErr}", 12f, false, Color.parseColor("#E5484D"))); l.addView(tv("点此重试", 12f, true, accent).apply { setPadding(0, dp(6), 0, 0); setOnClickListener { fetchPluginMarket() } }); body.addView(l, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
        if (pluginMarketItems.isNotEmpty()) {
            // 分类胶囊
            val csc = HorizontalScrollView(this); csc.isHorizontalScrollBarEnabled = false; val crow = LinearLayout(this); crow.orientation = LinearLayout.HORIZONTAL; crow.setPadding(0, dp(8), 0, dp(2))
            val cats = ArrayList<Pair<String, String>>(); cats.add("全部" to "全部"); cats.addAll(pluginMarketCats)
            cats.forEach { (key, label) -> val sel = pluginMarketCat == label; crow.addView(tv(label, 11.5f, sel, if (sel) accent else muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (sel) soft else card, 100, if (sel) soft else stroke); setOnClickListener { pluginMarketCat = label; pluginMarketShown = 30; render() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(5) }) }
            csc.addView(crow); body.addView(csc)
            val qlow = pluginMarketQuery.trim(); val catName = pluginMarketCat
            val filtered = pluginMarketItems.filter { (catName == "全部" || it.category == catName) && (qlow.isBlank() || it.name.contains(qlow, true) || it.desc.contains(qlow, true) || it.author.contains(qlow, true) || it.pkg.contains(qlow, true)) }
            val sorted = when (pluginMarketSort) { 1 -> filtered.sortedByDescending { it.stars }; 2 -> filtered.sortedByDescending { it.downloads }; 3 -> filtered.sortedByDescending { it.updated }; else -> filtered.sortedWith(compareByDescending<PluginItem> { it.stars }.thenByDescending { it.downloads }) }
            val srow = LinearLayout(this); srow.orientation = LinearLayout.HORIZONTAL; srow.gravity = Gravity.CENTER_VERTICAL; srow.setPadding(dp(2), dp(6), dp(2), dp(0))
            listOf("综合", "星标", "下载", "最近").forEachIndexed { i, n -> val sel = pluginMarketSort == i; srow.addView(tv(n, 11f, sel, if (sel) accent else muted).apply { setPadding(dp(9), dp(4), dp(9), dp(4)); background = round(if (sel) soft else Color.TRANSPARENT, 100); setOnClickListener { pluginMarketSort = i; pluginMarketShown = 30; render() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(2) }) }
            srow.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); srow.addView(tv("共 ${filtered.size} 个", 10.5f, false, muted)); body.addView(srow)
            if (filtered.isEmpty()) { body.addView(tv("没有找到匹配的插件，换个关键词或分类试试。", 12f, false, muted).apply { setPadding(dp(4), dp(14), 0, 0) }) }
            sorted.take(pluginMarketShown).forEach { p ->
                val item = cardView(11); item.background = round(card, 16, stroke)
                val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL
                h.addView(icon(pluginGlyph(p.name + " " + p.desc), 15, accent, soft), LinearLayout.LayoutParams(dp(30), dp(30)))
                val hc = LinearLayout(this); hc.orientation = LinearLayout.VERTICAL; hc.setPadding(dp(9), 0, 0, 0)
                val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL; tr.addView(tv(p.name, 13.5f, true, text).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, -2, 1f)); hc.addView(tr)
                hc.addView(tv("${p.author} · v${p.version.ifBlank { "?" }} · ${p.category.ifBlank { "其他" }}", 10.5f, false, accent).apply { setPadding(0, dp(1), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
                h.addView(hc, LinearLayout.LayoutParams(0, -2, 1f)); h.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(17), dp(17))); item.addView(h)
                item.addView(tv(p.desc.ifBlank { "暂无中文描述" }, 11.5f, false, muted).apply { setPadding(0, dp(5), 0, 0); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
                val meta = "★ ${fmtK(p.stars)}  ·  ↓ ${fmtK(p.downloads)}/30天  ·  ${p.pkg}"
                item.addView(tv(meta, 10f, false, muted).apply { setPadding(0, dp(4), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
                item.setOnClickListener { haptic(it)
                    val repoText = p.repo.ifBlank { "—" }
                    AlertDialog.Builder(this@MainActivity).setTitle(p.name).setMessage("${p.desc.ifBlank { "暂无中文描述" }}\n\n仓库：$repoText\nnpm 包：${p.pkg}\n最新版本：${p.version}\n分类：${p.category}\n星标：${p.stars} · 30 天下载：${p.downloads}\n\nAndroid 端不运行 npm 插件进程，安装请在桌面端执行：\ndsh plugin --profile web add ${p.pkg}")
                        .setPositiveButton("复制安装命令") { _, _ -> copyText("dsh plugin --profile web add ${p.pkg}"); toast("已复制安装命令") }
                        .setNeutralButton(if (p.repo.startsWith("http")) "打开 GitHub" else "打开详情页") { _, _ -> val url = if (p.repo.startsWith("http")) p.repo else p.homepage; if (url.startsWith("http")) runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }.onFailure { toast("没有可用的浏览器") } }
                        .setNegativeButton("关闭", null).show()
                }
                body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(7) })
            }
            if (sorted.size > pluginMarketShown) {
                val remain = sorted.size - pluginMarketShown
                body.addView(tv("显示更多（还有 $remain 个）", 12f, true, accent).apply { gravity = Gravity.CENTER; setPadding(0, dp(9), 0, dp(9)); background = round(card, 14, stroke); setOnClickListener { pluginMarketShown += 30; render() } }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            } else if (sorted.isNotEmpty()) body.addView(tv("已显示全部 ${sorted.size} 个结果", 10.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) })
        }
        if (!pluginMarketLoading && pluginMarketErr.isEmpty() && pluginMarketItems.isEmpty()) handler.post { fetchPluginMarket() }
    }
    private fun fetchPluginMarket() {
        if (pluginMarketLoading) return; pluginMarketLoading = true; pluginMarketErr = ""; render()
        thread {
            val out = ArrayList<PluginItem>(); var err = ""; val cats = ArrayList<Pair<String, String>>()
            val urls = arrayOf("https://awesome-dsh-plugin.com/index.json", "https://cdn.jsdelivr.net/npm/dsh-plugin-catalog/index.json")
            for (u in urls) {
                try {
                    val c = URL(u).openConnection() as HttpURLConnection; c.connectTimeout = 12000; c.readTimeout = 25000; c.setRequestProperty("Accept", "application/json"); c.setRequestProperty("User-Agent", "DeepSeekHarness-Android/$VERSION")
                    val code = c.responseCode; if (code !in 200..299) { err = "HTTP $code"; continue }
                    val txt = c.inputStream.bufferedReader().use { it.readText() }
                    val o = JSONObject(txt)
                    if (o.optInt("format", 0) != 1) { err = "索引格式不是 format 1"; continue }
                    val catsObj = o.optJSONObject("metadata")?.optJSONObject("categories")
                    if (catsObj != null) { val ks = catsObj.keys(); while (ks.hasNext()) { val k = ks.next(); val zh = catsObj.optJSONObject(k)?.optJSONObject("title")?.optString("zh", k) ?: k; cats.add(k to zh) } }
                    val arr = o.optJSONArray("plugins") ?: JSONArray()
                    for (i in 0 until arr.length()) { val it = arr.optJSONObject(i) ?: continue
                        val nm = it.optString("name", it.optString("slug", "plugin")); if (nm.isBlank()) continue
                        val title = it.optString("title", nm)
                        val dsObj = it.optJSONObject("description"); val ds = dsObj?.optString("zh", dsObj.optString("en", "")) ?: it.optString("description", "")
                        val repoObj = it.optJSONObject("repository"); val repo = repoObj?.optString("url", "") ?: it.optString("repository", "")
                        val md = it.optJSONObject("metadata"); val cat = md?.optString("category", "") ?: ""; val sk = md?.optJSONObject("sortKeys"); val stars = sk?.optInt("github_stars", 0) ?: 0; val dl = sk?.optInt("downloads_30d", 0) ?: 0
                        val versions = it.optJSONArray("versions"); val last = if (versions != null && versions.length() > 0) versions.optJSONObject(versions.length() - 1) else null
                        val ver = last?.optString("version", "") ?: ""; val ts = last?.optLong("publishTimestamp", 0L) ?: 0L
                        val author = if (title.contains("/")) title.substringBefore("/") else if (repo.contains("github.com/")) repo.substringAfter("github.com/").substringBefore("/") else it.optString("author", "")
                        out.add(PluginItem(nm, ds.take(260), author, stars, nm, it.optString("homepage", ""), repo, dl, cat, ver, ts))
                    }
                    if (out.isNotEmpty()) { err = ""; break }
                } catch (e: Throwable) { err = e.message ?: e.javaClass.simpleName }
            }
            runOnUiThread { pluginMarketItems = out; pluginMarketCats = cats; pluginMarketErr = err; pluginMarketLoading = false; render() }
        }
    }
    private fun addAutoDialog() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(2))
        val n = edit("任务名称，如：每日简报"); val sch = edit("计划，如：每天 09:00 / 每周一 / 手动"); val pr = edit("要执行的提示词", "", true)
        col.addView(n); col.addView(sch, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }); col.addView(pr, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        AlertDialog.Builder(this@MainActivity).setTitle("新建自动化任务").setView(col).setPositiveButton("保存") { _, _ -> if (n.text.isNotBlank() && pr.text.isNotBlank()) { autos.add(JSONObject().put("name", n.text.toString()).put("schedule", sch.text.toString().ifBlank { "手动" }).put("prompt", pr.text.toString()).put("enabled", true).toString()); saveAll(); autoTab = 0; render() } }.setNegativeButton("取消", null).show()
    }
    private val autoTemplates = listOf(
        listOf("☀", "每日简报", "汇总工作区最近的变化和待跟进的事，列出今天先做什么。", "工作日 9:00", "汇总工作区最近的变化和待跟进的事，列出今天先做什么。"),
        listOf("▣", "每周回顾", "回顾自己这周在工作区做的事，列出没收尾的事和下周先做什么。", "周五 16:00", "回顾自己这周在工作区做的事，列出没收尾的事和下周先做什么。"),
        listOf("◉", "问题扫描", "把新开的 issue 分成 bug、需求、提问，标出重复的和需要回复的。", "工作日 10:00", "把新开的 issue 分成 bug、需求、提问，标出重复的和需要回复的。"),
        listOf("⬡", "插件兼容检查", "DSH 出新版本时，检查已装的插件和自己做的插件要不要改。", "每天 10:00", "DSH 出新版本时，检查已装的插件和自己做的插件要不要改。"),
        listOf("▤", "主题和论文追踪", "搜索关注主题的新消息和 arXiv 新论文，各列几条要点。", "每天 9:00", "搜索关注主题的新消息和 arXiv 新论文，各列几条要点。"),
        listOf("⑂", "分支和 worktree 清理", "列出 PR 已合并或关闭的本地分支和 worktree，确认后再删。", "周五 17:00", "列出 PR 已合并或关闭的本地分支和 worktree，确认后再删。"),
        listOf("☁", "天气和出行", "今天和接下来三天的天气，要带伞或加衣时提一句。", "每天 7:30", "今天和接下来三天的天气，要带伞或加衣时提一句。"),
        listOf("☷", "一周运动计划", "按目标和每周能练的日子排好下周的运动计划。", "周日 20:00", "按目标和每周能练的日子排好下周的运动计划。")
    )
    private fun makeAutoFromTemplate(t: List<String>) { autos.add(JSONObject().put("name", t[1]).put("schedule", t[3]).put("prompt", t[4]).put("enabled", true).toString()); saveAll(); autoTab = 0; toast("已创建自动化任务：${t[1]}"); render() }
    private fun renderAutomations(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(2), dp(2), dp(2), dp(4))
        head.addView(tv("${autos.size} 个任务 · 本机定时", 11.5f, false, muted), LinearLayout.LayoutParams(0, -2, 1f))
        val split = LinearLayout(this); split.orientation = LinearLayout.HORIZONTAL; split.gravity = Gravity.CENTER_VERTICAL; split.background = round(accent, 100)
        split.addView(tv("＋ 新建", 11.5f, true, Color.WHITE).apply { isSingleLine = true; includeFontPadding = false; setPadding(dp(12), dp(6), dp(8), dp(6)); setOnClickListener { addAutoDialog() } }); val v = View(this); v.setBackgroundColor(0x55FFFFFF); split.addView(v, LinearLayout.LayoutParams(dp(1), dp(14))); split.addView(tv("⌄", 13f, true, Color.WHITE).apply { setPadding(dp(8), dp(4), dp(9), dp(6)); setOnClickListener { val pm = PopupMenu(this@MainActivity, it); pm.menu.add("新建自动化任务"); pm.menu.add("浏览推荐模板"); pm.menu.add("暂停全部"); pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "新建自动化任务" -> addAutoDialog(); "暂停全部" -> { for (i in autos.indices) { val o = JSONObject(autos[i]); o.put("enabled", false); autos[i] = o.toString() }; saveAll(); render() }; else -> toast("推荐模板见下方列表") }; true }; pm.show() } })
        head.addView(split); body.addView(head)
        val tabs = LinearLayout(this); tabs.orientation = LinearLayout.HORIZONTAL; tabs.setPadding(0, dp(6), 0, dp(4))
        listOf("已开启", "已暂停", "已结束", "全部").forEachIndexed { i, n -> val sel = autoTab == i; tabs.addView(tv(n, 12.5f, sel, if (sel) accent else muted).apply { gravity = Gravity.CENTER; setPadding(dp(11), dp(6), dp(11), dp(6)); background = round(if (sel) soft else Color.TRANSPARENT, 100); setOnClickListener { autoTab = i; render() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(4) }) }
        body.addView(tabs)
        val searchRow = LinearLayout(this); searchRow.orientation = LinearLayout.HORIZONTAL; searchRow.gravity = Gravity.CENTER_VERTICAL; searchRow.background = round(card, 14, stroke); searchRow.setPadding(dp(12), dp(0), dp(10), dp(0))
        searchRow.addView(tv("⌕", 17f, false, muted)); val se = edit("搜索自动化任务", autoQuery); se.background = null; se.setTextSize(13f * fontScale); se.minHeight = dp(30); se.setPadding(dp(8), dp(5), dp(8), dp(5)); se.setOnEditorActionListener { _, _, _ -> autoQuery = se.text.toString().trim(); render(); true }; searchRow.addView(se, LinearLayout.LayoutParams(0, -2, 1f)); body.addView(searchRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val all = autos.map { runCatching { JSONObject(it) }.getOrElse { JSONObject() } }.filter { o -> autoQuery.isBlank() || o.optString("name").contains(autoQuery, true) || o.optString("prompt").contains(autoQuery, true) }
        val filtered = all.filter { o -> val en = o.optBoolean("enabled", true); when (autoTab) { 0 -> en; 1 -> !en; 2 -> false; else -> true } }
        if (filtered.isEmpty()) {
            val empty = LinearLayout(this); empty.orientation = LinearLayout.VERTICAL; empty.gravity = Gravity.CENTER_HORIZONTAL; empty.setPadding(0, dp(28), 0, dp(18))
            empty.addView(EmptyAutoArtView(this), LinearLayout.LayoutParams(dp(110), dp(76)).apply { gravity = Gravity.CENTER_HORIZONTAL })
            empty.addView(tv("没有${listOf("已开启", "已暂停", "已结束", "全部")[autoTab]}的自动化任务", 12.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, dp(12)) })
            empty.addView(tv("新建自动化任务", 12.5f, true, text).apply { gravity = Gravity.CENTER; setPadding(dp(22), dp(8), dp(22), dp(8)); background = round(card, 100, stroke); setOnClickListener { addAutoDialog() } }); body.addView(empty, LinearLayout.LayoutParams(-1, -2))
        } else {
            filtered.forEach { o -> val idx = autos.indexOfFirst { runCatching { JSONObject(it).optString("name") == o.optString("name") }.getOrDefault(false) }; val en = o.optBoolean("enabled", true); val item = cardView(14)
                val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; h.addView(tv(o.optString("name", "任务"), 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv(if (en) "已开启" else "已暂停", 11f, true, if (en) accent else muted).apply { setPadding(dp(8), dp(5), dp(8), dp(5)); background = round(if (en) soft else (if (dark) 0xFF2A3040 else 0xFFF0F2F7).toInt(), 100); setOnClickListener { val oo = JSONObject(autos[idx]); oo.put("enabled", !en); autos[idx] = oo.toString(); saveAll(); render() } }); item.addView(h)
                item.addView(tv("◷ ${o.optString("schedule", "手动")}", 12f, false, muted).apply { setPadding(0, dp(7), 0, 0) }); item.addView(tv(o.optString("prompt", ""), 12.5f, false, text).apply { setPadding(0, dp(7), 0, 0); maxLines = 3; ellipsize = android.text.TextUtils.TruncateAt.END })
                val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.setPadding(0, dp(10), 0, 0); r.addView(btn("▶ 立即运行", true) { val ss = newSession("自动化"); ss.title = o.optString("name", "自动化任务"); page = 0; chatTab = 0; render(); sendPrompt(o.optString("prompt", "")) }, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(btn("删除", false) { if (idx >= 0) autos.removeAt(idx); saveAll(); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); item.addView(r); body.addView(item, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        }
        body.addView(tv("推荐模板", 11.5f, true, muted).apply { setPadding(dp(4), dp(18), 0, dp(4)) })
        autoTemplates.forEach { t -> val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(dp(2), dp(7), dp(2), dp(7))
            row.addView(tv(t[0], 16f, false, text).apply { gravity = Gravity.CENTER; background = round(tint, 12) }, LinearLayout.LayoutParams(dp(38), dp(38)))
            val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.setPadding(dp(11), 0, 0, 0); cc.addView(tv(t[1], 13.5f, true)); cc.addView(tv(t[2], 11.5f, false, muted).apply { setPadding(0, dp(2), 0, dp(3)); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END }); cc.addView(tv("◷ ${t[3]}", 10.5f, false, muted)); row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f))
            row.setOnClickListener { makeAutoFromTemplate(t) }; body.addView(row, LinearLayout.LayoutParams(-1, -2))
        }
    }
    private fun fmtTok(v: Double): String = if (v >= 1_000_000) "%.1fM".format(v / 1_000_000) else if (v >= 1000) "%.1fk".format(v / 1000) else "%.0f".format(v)
    private fun renderContext(body: LinearLayout) {
        val s = cur(); val sysParts = buildSystemParts(s); val sysText = sysParts.joinToString("\n\n")
        val sysTok = estTokens(sysText)
        val memTok = sysParts.filter { it.startsWith("【长期记忆】") }.sumOf { estTokens(it) }
        val hist = contextHistory(s).filter { !(it.role == "assistant" && (it.content == "正在思考…" || it.content.startsWith("正在调用工具"))) }
        val histTok = hist.sumOf { estTokens(it.content) + estTokens(it.reasoning) }
        val total = sysTok + histTok; val pct = (total * 100.0 / TOKEN_LIMIT).coerceIn(0.0, 100.0)
        // 顶部真实用量
        val top = cardView(15); top.background = round(card, 18, stroke)
        top.addView(tv("下一次请求会发送的上下文", 15.5f, true))
        top.addView(tv("≈ ${fmtTok(total.toDouble())} tokens", 24f, true).apply { setPadding(0, dp(8), 0, dp(2)) })
        top.addView(tv("当前会话上限 ${fmtTok(TOKEN_LIMIT.toDouble())} · 占 ${"%.2f".format(pct)}% · 本机按字符估算，真实计费以服务端为准", 11.5f, false, muted))
        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 1000; progress = (pct * 10).toInt() }
        top.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val bt = LinearLayout(this); bt.orientation = LinearLayout.HORIZONTAL; bt.gravity = Gravity.END; bt.setPadding(0, dp(8), 0, 0)
        bt.addView(pill("查看系统提示词", false) { infoDialog("本轮系统提示词（真实内容）", sysText.ifBlank { "本轮没有系统提示词" }) })
        top.addView(bt); body.addView(top, LinearLayout.LayoutParams(-1, -2))
        // 真实构成
        sectionLabel(body, "本轮上下文构成", "只统计实际会发进请求的内容；没有费用、缓存命中这些拿不到的数据。")
        val comp = cardView(14)
        fun compRow(label: String, value: String, tok: Long, note: String) {
            val r = LinearLayout(this); r.orientation = LinearLayout.VERTICAL; r.setPadding(0, dp(7), 0, dp(7))
            val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL
            h.addView(tv(label, 13f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv("$value · ≈${fmtTok(tok.toDouble())} tok", 11.5f, true, accent)); r.addView(h)
            r.addView(tv(note, 11f, false, muted).apply { setPadding(0, dp(2), 0, 0) }); comp.addView(r)
            val line = View(this); line.setBackgroundColor(stroke); comp.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        }
        compRow("系统提示词", "含角色/权限/推理等级/自定义", (sysTok - memTok).coerceAtLeast(0), if (s.agentPrompt.isNotBlank()) "已包含智能体「${s.agentName}」设定" else "未启用智能体设定")
        compRow("长期记忆", if (memoryEnabled) "${memories.size} 条" else "已关闭注入", if (memoryEnabled && !s.isPrivate) memTok else 0, if (s.isPrivate) "私密聊天不注入长期记忆" else if (memoryEnabled) "可在记忆页增删" else "在记忆页打开“注入长期记忆”后生效")
        compRow("聊天历史", "${hist.size} 条（最多发最近 30 条）", histTok, "含本会话最近消息的分析与正文；图片按 Base64 随消息发送，不计入文字估算")
        compRow("本机插件工具", "${enabledNativePlugins().size} 个已启用", 0, enabledNativePlugins().joinToString("、") { it.name }.ifBlank { "未启用任何本机插件" } + "（工具 schema 由服务端计 token，本机不估）")
        body.addView(comp, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        // 真实消息列表
        sectionLabel(body, "当前会话消息（${s.msgs.size} 条）", "每条按字符估算 token；超出最近 30 条的旧消息不会随下一次请求发送。")
        val listCard = cardView(12)
        if (s.msgs.isEmpty()) listCard.addView(tv("当前会话还没有消息。", 12.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) })
        s.msgs.takeLast(14).forEachIndexed { i, m ->
            val idx = s.msgs.size - minOf(14, s.msgs.size) + i
            val r = LinearLayout(this); r.orientation = LinearLayout.VERTICAL; r.setPadding(0, dp(6), 0, dp(6))
            val role = when (m.role) { "user" -> "用户"; "assistant" -> "助手"; else -> m.role }
            r.addView(tv("#${idx + 1} $role · ≈${estTokens(m.content) + estTokens(m.reasoning)} tok", 11f, true, if (m.role == "user") accent else muted))
            r.addView(tv((if (m.reasoning.isNotBlank()) "分析：${m.reasoning.take(50)} … " else "") + m.content.ifBlank { if (m.toolTrace.isNotBlank()) "[已调用插件工具]" else "(空)" }.replace("\n", " ").take(90), 12f, false, muted).apply { setPadding(0, dp(2), 0, 0) })
            listCard.addView(r)
            val line = View(this); line.setBackgroundColor(stroke); listCard.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        }
        body.addView(listCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        if (s.msgs.size > 4) {
            body.addView(btn("清理早期消息（保留最近 2 轮，减少上下文）", false) {
                val ms = s.msgs; val keep = 4; val drop = ms.size - keep
                AlertDialog.Builder(this@MainActivity).setTitle("清理早期消息").setMessage("将删除最早的 $drop 条消息，只保留最近 $keep 条。这不是摘要，删除后无法恢复，也不会减少已产生的服务端费用。").setPositiveButton("清理") { _, _ -> while (s.msgs.size > keep) s.msgs.removeAt(0); s.updated = System.currentTimeMillis(); saveAll(); render(); toast("已移除 $drop 条早期消息") }.setNegativeButton("取消", null).show()
            }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
        // 本机真实统计
        val allMsgs = sessions.sumOf { it.msgs.size }; val allTok = sessions.sumOf { sessionTokens(it) }
        val stat = cardView(14); stat.addView(tv("本机会话统计", 14f, true))
        val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.setPadding(0, dp(8), 0, 0)
        listOf("会话" to "${sessions.size}", "消息" to "$allMsgs", "估算 tokens" to fmtTok(allTok.toDouble())).forEach { (k, v) ->
            val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.gravity = Gravity.CENTER
            c.addView(tv(v, 17f, true, text)); c.addView(tv(k, 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) }); sr.addView(c, LinearLayout.LayoutParams(0, -2, 1f))
        }
        stat.addView(sr); body.addView(stat, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun renderContextLegacy(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(2), dp(2), dp(2), dp(2))
        head.addView(tv("⚙ 统计设置", 11f, true, text).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(card, 100, stroke); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("上下文洞察设置").setMessage("统计口径：基于本机会话消息估算 token（中文约 0.62/字，英文约 0.28/词）；费用按 DeepSeek 参考价估算，仅作展示。").setPositiveButton("知道了", null).show() } }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) })
        val liveRow = LinearLayout(this); liveRow.orientation = LinearLayout.HORIZONTAL; liveRow.gravity = Gravity.CENTER_VERTICAL
        val dot = View(this); dot.background = round(muted, 100); liveRow.addView(dot, LinearLayout.LayoutParams(dp(6), dp(6)).apply { rightMargin = dp(6) })
        liveRow.addView(tv("本机估算 · 随会话实时统计", 11f, false, muted)); head.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); head.addView(liveRow); body.addView(head, LinearLayout.LayoutParams(-1, -2))
        val now = System.currentTimeMillis(); val days = when (anaPeriod) { 0 -> 30; 1 -> 7; else -> 1 }; val startMs = now - (days - 1) * 86400000L - 3600000L
        val selRow = LinearLayout(this); selRow.orientation = LinearLayout.HORIZONTAL; selRow.gravity = Gravity.CENTER_VERTICAL; selRow.setPadding(0, dp(8), 0, dp(2))
        val dateChip = LinearLayout(this); dateChip.orientation = LinearLayout.HORIZONTAL; dateChip.gravity = Gravity.CENTER_VERTICAL; dateChip.setPadding(dp(10), dp(5), dp(6), dp(5)); dateChip.background = round(card, 100, stroke); dateChip.addView(tv("${dfmt("yyyy-MM-dd", now - (days - 1) * 86400000L)} → ${dfmt("yyyy-MM-dd", now)}", 11f, false, text)); dateChip.addView(icon("chevronDown", 11, muted), LinearLayout.LayoutParams(dp(14), dp(14)).apply { leftMargin = dp(3) }); dateChip.setOnClickListener { haptic(it); pickChoice("统计周期", listOf("近 30 天", "近 7 天", "今天"), listOf("近 30 天", "近 7 天", "今天")[anaPeriod]) { v -> anaPeriod = when (v) { "近 7 天" -> 1; "今天" -> 2; else -> 0 }; render() } }; selRow.addView(dateChip, LinearLayout.LayoutParams(-2, -2))
        selRow.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        val seg = LinearLayout(this); seg.orientation = LinearLayout.HORIZONTAL; seg.setPadding(dp(3), dp(3), dp(3), dp(3)); seg.background = round(card, 12, stroke)
        listOf("今天", "近 7 天", "近 30 天").forEachIndexed { i, n -> val key = when (n) { "近 7 天" -> 1; "今天" -> 2; else -> 0 }; val sel = anaPeriod == key; seg.addView(tv(n, 11f, true, if (sel) Color.WHITE else muted).apply { setPadding(dp(9), dp(5), dp(9), dp(5)); background = if (sel) round(accent, 8) else null; setOnClickListener { anaPeriod = key; render() } }) }
        selRow.addView(seg); body.addView(selRow)
        val ss = sessions.filter { it.updated >= startMs }
        val sysBase = 120.0; val enabledSkills = SKILLS.filter { skills.contains(it.first) }; val skillChars = enabledSkills.sumOf { it.first.length + it.second.length }; val memChars = memories.sumOf { it.length }
        var sysT = 0.0; var skillT = 0.0; var injectT = 0.0; var userT = 0.0; var thinkT = 0.0; var replyT = 0.0
        ss.forEach { se -> val ur = se.msgs.count { it.role == "user" }; if (ur > 0) { sysT += ur * (sysBase + 60); skillT += ur * estTokens(enabledSkills.joinToString { it.second }); injectT += ur * estTokens(memories.joinToString { it }) }; userT += se.msgs.filter { it.role == "user" }.sumOf { estTokens(it.content) }; thinkT += se.msgs.sumOf { estTokens(it.reasoning) }; replyT += se.msgs.filter { it.role == "assistant" }.sumOf { estTokens(it.content) } }
        val toolDefT = 0.0; val toolCallT = 0.0
        val totalRaw = sysT + toolDefT + userT + injectT + skillT + toolCallT + thinkT + replyT; val totalT = totalRaw.coerceAtLeast(1.0)
        val cost = (totalT * 0.55 * 2.0 + (thinkT + replyT) * 8.0) / 1_000_000.0
        val rounds = ss.sumOf { it.msgs.count { m -> m.role == "user" } }; var activeMs = 0L; ss.forEach { se -> val ts = se.msgs.map { it.ts }; if (ts.size >= 2) activeMs += (ts.maxOrNull()!! - ts.minOrNull()!!) }
        val activeMin = activeMs / 60000L; val durTxt = if (activeMin >= 60) "${activeMin / 60}小时${activeMin % 60}分钟" else "${activeMin}分钟"
        fun kpi(title: String, value: String, sub: String): LinearLayout { val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.gravity = Gravity.CENTER; c.minimumHeight = dp(78); c.setPadding(dp(6), dp(7), dp(6), dp(7)); c.background = round(card, 16, stroke); c.addView(tv(title, 10.5f, false, muted).apply { gravity = Gravity.CENTER }); c.addView(tv(value, 17f, true, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(2), 0, dp(2)); maxLines = 1 }); c.addView(tv(sub, 10f, false, muted).apply { gravity = Gravity.CENTER; maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }); return c }
        fun kpiRow(a: LinearLayout, b: LinearLayout) { val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.setPadding(0, dp(6), 0, 0); r.addView(a, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(4) }); r.addView(b, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(4) }); body.addView(r) }
        kpiRow(kpi("全部会话", "${ss.size}", "其中已归档 0 个"), kpi("Token 消耗", fmtTok(totalRaw), "轮次 $rounds"))
        kpiRow(kpi("预估费用", "¥${"%.2f".format(cost)}", "已计价 ${ss.size}/${ss.size} 个会话"), kpi("缓存命中", "0.00%", "含 0 个会话"))
        kpiRow(kpi("工具调用", "0", "工具执行 0 分钟"), kpi("活跃时长", durTxt, "模型调用 ${rounds} 次"))
        // 7 day bar chart
        val dayT = DoubleArray(7); val dayC = DoubleArray(7); val cal = java.util.Calendar.getInstance()
        for (i in 0 until 7) { val c2 = java.util.Calendar.getInstance(); c2.add(java.util.Calendar.DAY_OF_YEAR, -(6 - i)); val key = dfmt("yyyy-MM-dd", c2.timeInMillis); var t = 0.0; sessions.filter { dfmt("yyyy-MM-dd", it.updated) == key }.forEach { se -> t += se.msgs.sumOf { estTokens(it.content) + estTokens(it.reasoning) }.toDouble() + 180 }; dayT[i] = t; dayC[i] = t * 2.0 / 1_000_000.0; cal.timeInMillis = c2.timeInMillis }
        val bc = cardView(14); bc.addView(tv("◉ 近 7 天用量", 14.5f, true)); bc.addView(BarChartView(this, (0 until 7).map { i -> val c2 = java.util.Calendar.getInstance(); c2.add(java.util.Calendar.DAY_OF_YEAR, -(6 - i)); dfmt("MM-dd", c2.timeInMillis) }, dayT.toList(), dayC.toList()), LinearLayout.LayoutParams(-1, dp(190)).apply { topMargin = dp(10) })
        val leg = LinearLayout(this); leg.orientation = LinearLayout.HORIZONTAL; leg.gravity = Gravity.CENTER; leg.addView(tv("■", 11f, false, Color.parseColor("#4C8DF6"))); leg.addView(tv(" 代币   ", 10.5f, false, muted)); leg.addView(tv("■", 11f, false, Color.parseColor("#2ECC71"))); leg.addView(tv(" 费用（估算）", 10.5f, false, muted)); bc.addView(leg); body.addView(bc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // heatmap
        val hv = IntArray(84); val todayKey = dfmt("yyyy-MM-dd", now); for (i in 0 until 84) { val c2 = java.util.Calendar.getInstance(); c2.add(java.util.Calendar.DAY_OF_YEAR, -(83 - i)); val k = dfmt("yyyy-MM-dd", c2.timeInMillis); var t = 0; sessions.filter { dfmt("yyyy-MM-dd", it.updated) == k }.forEach { se -> t += se.msgs.sumOf { estTokens(it.content) + estTokens(it.reasoning) }.toInt() }; hv[i] = t }
        val hc = cardView(14); val hhr = LinearLayout(this); hhr.orientation = LinearLayout.HORIZONTAL; hhr.gravity = Gravity.CENTER_VERTICAL; hhr.addView(tv("◔ 活跃度", 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); hhr.addView(tv("按日期筛选", 11.5f, false, muted)); val hseg = LinearLayout(this); hseg.orientation = LinearLayout.HORIZONTAL; hseg.setPadding(dp(3), dp(3), dp(3), dp(3)); hseg.background = round((if (dark) 0xFF232838 else 0xFFF0F2F7).toInt(), 10); hseg.addView(tv("会话", 11f, false, muted).apply { setPadding(dp(8), dp(5), dp(8), dp(5)) }); hseg.addView(tv("Token 消耗", 11f, true, Color.WHITE).apply { setPadding(dp(8), dp(5), dp(8), dp(5)); background = round(accent, 8) }); hhr.addView(hseg, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); hc.addView(hhr); hc.addView(HeatmapView(this, hv.toList()), LinearLayout.LayoutParams(-1, dp(190)).apply { topMargin = dp(6) }); body.addView(hc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // token donut stats
        val cols = listOf("#5B6CFF", "#FFB020", "#2ECC71", "#A855F7", "#FF7A1A", "#14C8B8", "#8B5CF6", "#EC4899").map { Color.parseColor(it) }
        val parts = listOf(sysT, toolDefT, userT, injectT, skillT, toolCallT, thinkT, replyT)
        val names = listOf("系统提示词", "工具定义", "用户消息", "注入内容", "技能注入", "工具调用", "模型思考", "模型回复")
        val tc = cardView(14); tc.addView(tv("◉ Token 统计", 14.5f, true))
        val tbody = LinearLayout(this); tbody.orientation = LinearLayout.HORIZONTAL; tbody.gravity = Gravity.CENTER_VERTICAL; tbody.setPadding(0, dp(8), 0, 0)
        tbody.addView(DonutView(this, parts.map { it.toFloat() }, cols, fmtTok(totalRaw), "总用量"), LinearLayout.LayoutParams(0, dp(190), 0.42f))
        val tleg = LinearLayout(this); tleg.orientation = LinearLayout.VERTICAL; tleg.setPadding(dp(8), 0, 0, 0)
        names.forEachIndexed { i, n -> val pct = parts[i] / totalT * 100.0; val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(0, dp(2), 0, dp(2)); r.addView(tv("■", 10f, false, cols[i])); val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv(n, 11.5f, true)); cc.addView(tv("≈${fmtTok(parts[i])}", 9.5f, false, muted)); r.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv("${"%.1f".format(pct)}%", 11.5f, true)); tleg.addView(r) }
        tbody.addView(tleg, LinearLayout.LayoutParams(0, -2, 0.58f)); tc.addView(tbody); body.addView(tc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // time stats
        val thinkSec = thinkT / 18.0; val replySec = replyT / 40.0; val waitSec = rounds * 2.5 + 20; val otherSec = 10.0
        val tparts = listOf(waitSec, thinkSec, replySec, 2.0, 0.0, otherSec); val tcols = listOf("#3B82F6", "#8B5CF6", "#EC4899", "#FB923C", "#14B8A6", "#94A3B8").map { Color.parseColor(it) }; val tnames = listOf("模型等待", "模型思考", "模型回复", "工具参数", "工具执行", "其他开销"); val tsec = tparts.sum().coerceAtLeast(1.0)
        val timeCard = cardView(14); val thr = LinearLayout(this); thr.orientation = LinearLayout.HORIZONTAL; thr.gravity = Gravity.CENTER_VERTICAL; thr.addView(tv("◔ 耗时统计", 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); thr.addView(tv("会话累计   ", 11.5f, false, muted)); thr.addView(tv("输出速度 40 tok/s", 11.5f, true)); timeCard.addView(thr)
        val tmBody = LinearLayout(this); tmBody.orientation = LinearLayout.HORIZONTAL; tmBody.gravity = Gravity.CENTER_VERTICAL; tmBody.setPadding(0, dp(8), 0, 0); val totalMin = (tsec / 60).toInt()
        tmBody.addView(DonutView(this, tparts.map { it.toFloat() }, tcols, if (totalMin >= 60) "${totalMin / 60}小时${totalMin % 60}分钟" else "${totalMin}分钟", "活跃时长"), LinearLayout.LayoutParams(0, dp(180), 0.42f))
        val tmLeg = LinearLayout(this); tmLeg.orientation = LinearLayout.VERTICAL; tmLeg.setPadding(dp(8), 0, 0, 0)
        tnames.forEachIndexed { i, n -> val pct = tparts[i] / tsec * 100.0; val sec = tparts[i].toInt(); val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(0, dp(2), 0, dp(2)); r.addView(tv("■", 10f, false, tcols[i])); val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv(n, 11.5f, true)); cc.addView(tv("${if (sec >= 60) "${sec / 60}分${sec % 60}秒" else "${sec}秒"} · ${if (i == 0) "${rounds} 次" else "${(parts[i] / 30).toInt().coerceAtLeast(if (i == 5) 0 else 1)} 个内容块"}", 9.5f, false, muted)); r.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv(if (pct < 0.1 && pct > 0) "<0.1%" else "${"%.1f".format(pct)}%", 11.5f, true)); tmLeg.addView(r) }
        tmBody.addView(tmLeg, LinearLayout.LayoutParams(0, -2, 0.58f)); timeCard.addView(tmBody); body.addView(timeCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // project distribution
        val pc = cardView(14); val phr2 = LinearLayout(this); phr2.orientation = LinearLayout.HORIZONTAL; phr2.gravity = Gravity.CENTER_VERTICAL; phr2.addView(tv("▱ 项目分布", 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); phr2.addView(tv("${ss.map { it.workspace }.distinct().size} 个项目 · ${fmtTok(totalT)}", 12f, false, text)); pc.addView(phr2)
        val wsGroups = ss.groupBy { it.workspace }; if (wsGroups.isEmpty()) pc.addView(tv("暂无项目数据", 12f, false, muted).apply { setPadding(0, dp(12), 0, dp(8)) })
        wsGroups.forEach { (ws, list) -> val wt = totalT * list.size / ss.size.coerceAtLeast(1); val row = LinearLayout(this); row.orientation = LinearLayout.VERTICAL; row.setPadding(dp(10), dp(10), dp(10), dp(10)); row.background = round((if (dark) 0xFF232838 else 0xFFF3F5F9).toInt(), 12); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.addView(tv("●", 9f, false, Color.parseColor("#3B82F6"))); hr.addView(tv("  $ws", 12.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); hr.addView(tv("×${list.size} · ${fmtTok(wt)}", 11.5f, false, muted)); row.addView(hr); val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 100; progress = (list.size * 100 / ss.size.coerceAtLeast(1)) }; row.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) }); pc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
        body.addView(pc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // skill loads
        val sc = cardView(14); val shr2 = LinearLayout(this); shr2.orientation = LinearLayout.HORIZONTAL; shr2.gravity = Gravity.CENTER_VERTICAL; shr2.addView(tv("✧ 技能加载", 14.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); shr2.addView(tv("${enabledSkills.size} 个技能 · ${if (enabledSkills.isEmpty()) 0 else rounds.takeIf { it > 0 } ?: 0} 次加载", 12f, false, text)); sc.addView(shr2)
        if (enabledSkills.isEmpty()) sc.addView(tv("暂无技能加载记录", 12f, false, muted).apply { setPadding(0, dp(12), 0, dp(8)) }) else enabledSkills.take(3).forEach { (n, _) -> val row = LinearLayout(this); row.orientation = LinearLayout.VERTICAL; row.setPadding(dp(10), dp(10), dp(10), dp(10)); row.background = round((if (dark) 0xFF232838 else 0xFFF3F5F9).toInt(), 12); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.addView(tv("●", 9f, false, Color.parseColor("#22C55E"))); hr.addView(tv("  $n", 12.5f, true), LinearLayout.LayoutParams(0, -2, 1f)); hr.addView(tv("×$rounds", 11.5f, false, muted)); row.addView(hr); val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 100; progress = 100 }; row.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) }); sc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }) }
        body.addView(sc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun hTabs(body: LinearLayout, names: List<String>, sel: Int, underline: Boolean = true, cb: (Int) -> Unit) {
        val hs = HorizontalScrollView(this); hs.isHorizontalScrollBarEnabled = false; val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(0, dp(2), 0, 0)
        names.forEachIndexed { i, n -> val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER
            col.addView(tv(n, 13f, sel == i, if (sel == i) accent else muted).apply { setPadding(dp(6), dp(8), dp(6), dp(7)) })
            if (underline) { val line = View(this); line.setBackgroundColor(if (sel == i) accent else Color.TRANSPARENT); col.addView(line, LinearLayout.LayoutParams(-1, dp(2))) }
            col.setOnClickListener { cb(i) }; row.addView(col, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(8) }) }
        hs.addView(row); body.addView(hs, LinearLayout.LayoutParams(-1, -2))
        if (underline) { val d = View(this); d.setBackgroundColor(stroke); body.addView(d, LinearLayout.LayoutParams(-1, dp(1))) }
    }
    private fun segTabs(body: LinearLayout, names: List<String>, sel: Int, cb: (Int) -> Unit) {
        val bgRow = LinearLayout(this); bgRow.orientation = LinearLayout.HORIZONTAL; bgRow.setPadding(dp(4), dp(4), dp(4), dp(4)); bgRow.background = round(if (dark) 0xFF232838.toInt() else 0xFFF0F1F5.toInt(), 14)
        names.forEachIndexed { i, n -> val t = tv(n, 12.5f, sel == i, if (sel == i) text else muted).apply { gravity = Gravity.CENTER; setPadding(dp(6), dp(9), dp(6), dp(9)); background = if (sel == i) round(card, 11, if (dark) stroke else null) else null; setOnClickListener { cb(i) } }; bgRow.addView(t, LinearLayout.LayoutParams(0, -2, 1f)) }
        body.addView(bgRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun memStatCard(body: LinearLayout, label: String, big: String, sub: String, dot: Boolean = true, click: (() -> Unit)? = null) {
        val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.setPadding(dp(16), dp(14), dp(16), dp(14)); c.background = round(card, 18, stroke)
        val lr = LinearLayout(this); lr.orientation = LinearLayout.HORIZONTAL; lr.gravity = Gravity.CENTER_VERTICAL; if (dot) lr.addView(tv("●", 9f, false, Color.parseColor("#22C55E")), LinearLayout.LayoutParams(dp(16), -2)); lr.addView(tv(label, 13f, false, muted), LinearLayout.LayoutParams(0, -2, 1f)); lr.addView(tv("›", 17f, false, muted)); c.addView(lr)
        c.addView(tv(big, 19f, true, text).apply { setPadding(if (dot) dp(16) else 0, dp(7), 0, 0) }); c.addView(tv(sub, 12f, false, muted).apply { setPadding(if (dot) dp(16) else 0, dp(5), 0, 0) })
        if (click != null) c.setOnClickListener { click() }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun addMemoryDialog() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(2)); val e = edit("要长期记住的内容，如：我使用 Ubuntu 22.04 编译，回复尽量简洁", "", true); col.addView(e, LinearLayout.LayoutParams(-1, -2))
        AlertDialog.Builder(this@MainActivity).setTitle("存入记忆").setView(col).setPositiveButton("保存") { _, _ -> val v = e.text.toString().trim(); if (v.isNotEmpty()) { memories.add(v); saveAll(); toast("已存入记忆"); render() } }.setNegativeButton("取消", null).show()
    }
    private fun renderMemory(body: LinearLayout) {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        if (memTab !in 0..1) memTab = 0
        val memTok = memories.sumOf { estTokens(it) }
        val banner = tv("本机长期记忆 · ${memories.size} 条 · 注入${if (memoryEnabled) "已开启" else "已关闭"}（普通对话生效，私密聊天除外）", 12.5f, false, Color.parseColor(if (dark) "#F5C778" else "#A15C00")).apply { setPadding(dp(14), dp(10), dp(14), dp(10)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 14); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("记忆是怎么工作的").setMessage("记忆保存在本机应用私有存储 shared_prefs/$PREFS.xml。\n\n打开“注入长期记忆”后，每次普通对话会把全部记忆作为【长期记忆】放进系统提示词；私密聊天不注入，也不保存到历史。\n\nAndroid 端不运行桌面端 dsh-mnemon / Mem0 等远程 Provider，页面也不会伪造它们。").setPositiveButton("知道了", null).show() } }
        body.addView(banner, LinearLayout.LayoutParams(-1, -2))
        hTabs(body, listOf("状态", "运行时记忆"), memTab) { memTab = it; render() }
        when (memTab) {
            0 -> {
                val st = cardView(14); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.gravity = Gravity.CENTER_VERTICAL
                hr.addView(tv("注入长期记忆", 14f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); hr.addView(m3Switch(memoryEnabled) { on -> memoryEnabled = on; p.edit().putBoolean("memory_enabled", on).apply(); toast(if (on) "已开启：普通对话会带上长期记忆" else "已关闭：不再注入长期记忆"); render() }); st.addView(hr)
                st.addView(tv(if (memoryEnabled) "当前每轮普通对话都会注入全部 ${memories.size} 条记忆（≈${fmtTok(memTok.toDouble())} tokens）" else "当前不会把记忆发进请求；已保存的记忆仍保留在本机", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) })
                body.addView(st, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val f = File(filesDir.parentFile?.absolutePath + "/shared_prefs/$PREFS.xml"); val bytes = if (f.exists()) f.length() else 0L; val at = if (f.exists()) dfmt("yyyy-MM-dd HH:mm:ss", f.lastModified()) else "—"
                val sc = cardView(16); sc.addView(tv("本机记忆存储", 15f, true))
                sc.addView(tv("${filesDir.parentFile?.absolutePath}/shared_prefs/$PREFS.xml", 10.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(10)); setTextIsSelectable(true) })
                sc.addView(tv("SharedPreferences 文件占用 ${"%.1f".format(bytes / 1024.0)} KB · 最后修改 $at", 11.5f, false, muted))
                val rows = LinearLayout(this); rows.orientation = LinearLayout.HORIZONTAL; rows.setPadding(0, dp(12), 0, 0)
                listOf("记忆条数" to "${memories.size}", "估算 tokens" to fmtTok(memTok.toDouble()), "普通会话" to "${sessions.size}").forEach { (k, v) ->
                    val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.gravity = Gravity.CENTER
                    c.addView(tv(v, 17f, true, text)); c.addView(tv(k, 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) }); rows.addView(c, LinearLayout.LayoutParams(0, -2, 1f))
                }
                sc.addView(rows); body.addView(sc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                body.addView(btn("去管理记忆（${memories.size} 条）", true) { memTab = 1; render() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            }
            else -> {
                val note = tv("运行时记忆每轮常驻系统提示词；内容由你自己控制，支持粘贴文本或从 .txt / .md 按行导入。", 12.5f, false, muted).apply { setPadding(dp(14), dp(12), dp(14), dp(12)); background = round(if (dark) 0xFF232838.toInt() else 0xFFF0F2F7.toInt(), 14) }; body.addView(note, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
                val addRow = LinearLayout(this); addRow.orientation = LinearLayout.HORIZONTAL; addRow.gravity = Gravity.CENTER_VERTICAL; addRow.background = round(card, 14, stroke); addRow.setPadding(dp(12), dp(2), dp(6), dp(2))
                val mq = edit("筛选记忆…", memQuery); mq.background = null; mq.setTextSize(13f * fontScale); mq.setPadding(0, dp(6), 0, dp(6)); mq.addTextChangedListener(object : android.text.TextWatcher { override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) { memQuery = s.toString() }; override fun afterTextChanged(s: android.text.Editable?) {} })
                addRow.addView(mq, LinearLayout.LayoutParams(0, -2, 1f)); addRow.addView(tv("存入", 12.5f, true, accent).apply { setPadding(dp(10), dp(10), dp(10), dp(10)); setOnClickListener { addMemoryDialog() } }); body.addView(addRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val actions = LinearLayout(this); actions.orientation = LinearLayout.HORIZONTAL; actions.setPadding(0, dp(8), 0, 0)
                actions.addView(btn("＋ 存入记忆", true) { addMemoryDialog() }, LinearLayout.LayoutParams(0, -2, 1f))
                actions.addView(btn("从文件导入", false) { importMemoryDialog() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); body.addView(actions)
                val filtered = memories.filter { memQuery.isBlank() || it.contains(memQuery, true) }
                if (filtered.isEmpty()) { val e = cardView(); e.addView(tv(if (memories.isEmpty()) "还没有长期记忆。点“存入记忆”添加一条，开启注入后每轮普通对话会自动带上。" else "没有匹配的记忆", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
                filtered.forEach { mem ->
                    val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL
                    h.addView(tv("MEMORY.md", 10.5f, true, accent).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(soft, 8) }); h.addView(tv("≈${fmtTok(estTokens(mem).toDouble())} tok", 10.5f, false, muted).apply { setPadding(dp(8), dp(4), 0, dp(4)) }); h.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
                    h.addView(tv("删除", 12f, true, Color.parseColor("#E5484D")).apply { setPadding(dp(8), dp(4), dp(4), dp(4)); setOnClickListener { val idx = memories.indexOf(mem); if (idx >= 0) { memories.removeAt(idx); saveAll(); toast("已删除这条记忆"); render() } } }); c.addView(h)
                    c.addView(tv(mem, 14f, false, text).apply { setPadding(0, dp(9), 0, dp(6)); setTextIsSelectable(true) }); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                }
            }
        }
    }
    private fun renderMemoryLegacy(body: LinearLayout) {
        val banner = tv("提示 1 条 · 本机持久化（远程只读同步不可用）", 12.5f, false, Color.parseColor(if (dark) "#F5C778" else "#A15C00")).apply { setPadding(dp(14), dp(10), dp(14), dp(10)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 14); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("记忆系统提示").setMessage("Android 端记忆保存在本机私有存储 SharedPreferences，并自动注入每次对话的系统提示词。桌面端 dsh-mnemon 的远程记忆空间需在 Windows/Ubuntu 端启用。").setPositiveButton("知道了", null).show() } }
        body.addView(banner, LinearLayout.LayoutParams(-1, -2))
        hTabs(body, listOf("状态", "运行时记忆", "项目档案", "记忆空间", "技能管理"), memTab) { memTab = it; render() }
        val totalBytes = sessions.sumOf { it.msgs.sumOf { m -> (m.content.length + m.reasoning.length).toLong() * 2 } } + memories.sumOf { it.length.toLong() * 2 }
        val kb = "%.1f".format(totalBytes / 1024.0)
        when (memTab) {
            0 -> {
                body.addView(tv("系统状态", 16.5f, true, text).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("本机记忆引擎、记忆 Provider 与各层存储的运行状态。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(4)) })
                val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(2), dp(8), dp(2), dp(6)); row.addView(pill("系统正常", false) { toast("记忆引擎运行正常") }); row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); row.addView(pill("版本", false) { AlertDialog.Builder(this@MainActivity).setTitle("版本信息").setMessage("DeepSeek Harness Android ${VERSION}（本机实现）\n存储：SharedPreferences · 应用私有目录\n当前占用：$kb KB").setPositiveButton("知道了", null).show() }); body.addView(row)
                val line = View(this); line.setBackgroundColor(stroke); body.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { topMargin = dp(4) })
                memStatCard(body, "记忆引擎", "本机记忆存储", "运行正常")
                memStatCard(body, "运行时记忆", "${memories.size} 项", "$kb KB 已使用") { memTab = 1; render() }
                memStatCard(body, "项目档案", "${sessions.size} 份活跃 · 0 份归档", "$kb KB / 10.0 MB 活跃容量") { memTab = 2; render() }
                memStatCard(body, "记忆空间", "${if (spaceOn) memories.size else 0} / ${memories.size} 已激活", if (spaceOn) "${memories.size} 条激活记忆" else "0 条激活记忆") { memTab = 3; render() }
                memStatCard(body, "技能管理", "${skills.size} 个技能", "自进化未开启") { memTab = 4; render() }
                val prov = cardView(16); val phr = LinearLayout(this); phr.orientation = LinearLayout.HORIZONTAL; phr.gravity = Gravity.CENTER_VERTICAL; phr.addView(tv("记忆 Provider", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); phr.addView(tv("本机 1 项", 11.5f, true, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); prov.addView(phr); prov.addView(tv("正在运行的 Provider 及其记忆空间的连接状态。", 12f, false, muted).apply { setPadding(0, dp(8), 0, dp(10)) }); val ln = View(this); ln.setBackgroundColor(stroke); prov.addView(ln, LinearLayout.LayoutParams(-1, dp(1))); val pr2 = LinearLayout(this); pr2.orientation = LinearLayout.HORIZONTAL; pr2.gravity = Gravity.CENTER_VERTICAL; pr2.setPadding(0, dp(12), 0, 0); pr2.addView(tv("远程 Provider（dsh-mnemon、Mem0、Zep）需在桌面端配置", 12f, false, muted), LinearLayout.LayoutParams(0, -2, 1f)); pr2.addView(tv("去配置", 13f, true, accent).apply { setPadding(dp(8), dp(4), 0, dp(4)); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("记忆 Provider").setMessage("移动端使用本机记忆 Provider（已启用 1 项）。其余 8 个远程 Provider（dsh-mnemon、Mem0、Zep 等）需在桌面端配置连接。").setPositiveButton("知道了", null).show() } }); prov.addView(pr2); body.addView(prov, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val store = cardView(16); val shr = LinearLayout(this); shr.orientation = LinearLayout.HORIZONTAL; shr.gravity = Gravity.CENTER_VERTICAL; shr.addView(tv("存储域", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); shr.addView(tv("全局", 11.5f, true, muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); store.addView(shr); store.addView(tv("运行时记忆、记忆空间与项目档案共用的存储位置。", 12f, false, muted).apply { setPadding(0, dp(8), 0, dp(10)) })
                val rootPath = runCatching { "${filesDir.parentFile?.absolutePath}/shared_prefs/$PREFS.xml" }.getOrDefault("/shared_prefs/$PREFS.xml"); val rootBox = LinearLayout(this); rootBox.orientation = LinearLayout.VERTICAL; rootBox.setPadding(dp(12), dp(12), dp(12), dp(12)); rootBox.background = round(if (dark) 0xFF222837.toInt() else 0xFFF3F5F9.toInt(), 14); rootBox.addView(tv("全局 · 本机持久化文件", 11.5f, false, muted)); rootBox.addView(tv(rootPath, 10.5f, false, text).apply { setPadding(0, dp(5), 0, dp(10)) }); rootBox.addView(tv("$kb KB", 17f, true, text)); rootBox.addView(tv("SharedPreferences 已启用", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); store.addView(rootBox); body.addView(store, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            }
            1 -> {
                body.addView(tv("运行时记忆", 16.5f, true, text).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("每轮对话常驻的精简上下文。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("${memories.size} 条记忆", false) {}, LinearLayout.LayoutParams(-2, -2))
                val note = tv("当前可在本机增删运行时记忆；已有内容会自动注入每次对话。", 12.5f, false, muted).apply { setPadding(dp(14), dp(12), dp(14), dp(12)); background = round(if (dark) 0xFF232838.toInt() else 0xFFF0F2F7.toInt(), 14) }; body.addView(note, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
                val userCard = cardView(14); userCard.addView(tv("USER.md", 10.5f, false, muted)); val ur = LinearLayout(this); ur.orientation = LinearLayout.HORIZONTAL; ur.gravity = Gravity.CENTER_VERTICAL; ur.addView(tv("用户画像", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); ur.addView(tv("0", 12f, true, muted).apply { setPadding(dp(10), dp(4), dp(10), dp(4)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100) }); userCard.addView(ur, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); body.addView(userCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                segTabs(body, listOf("全部 ${memories.size}", "工作记忆 ${memories.size}"), 0) { }
                val addRow = LinearLayout(this); addRow.orientation = LinearLayout.HORIZONTAL; addRow.gravity = Gravity.CENTER_VERTICAL; addRow.background = round(card, 14, stroke); addRow.setPadding(dp(12), dp(2), dp(6), dp(2)); val mq = edit("筛选…", memQuery); mq.background = null; mq.hint = "筛选…"; mq.setOnEditorActionListener { _, _, _ -> memQuery = mq.text.toString(); render(); true }; addRow.addView(mq, LinearLayout.LayoutParams(0, -2, 1f)); addRow.addView(tv("＋ 存入", 12.5f, true, accent).apply { setPadding(dp(8), dp(10), dp(8), dp(10)); setOnClickListener { addMemoryDialog() } }); body.addView(addRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                body.addView(btn("＋ 存入记忆", true) { addMemoryDialog() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
                val filtered = memories.filter { memQuery.isBlank() || it.contains(memQuery, true) }
                if (filtered.isEmpty()) { val e = cardView(); e.addView(tv(if (memories.isEmpty()) "还没有运行时记忆，点击上方「存入记忆」添加第一条。" else "没有匹配的记忆", 13f, false, muted)); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
                filtered.forEach { mem -> val idx = memories.indexOf(mem); val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; h.addView(tv("MEMORY.md", 10.5f, true, accent).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(soft, 8) }); h.addView(tv("关键", 10.5f, true, Color.parseColor("#A15C00")).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round(Color.parseColor(if (dark) "#33291A" else "#FFF4E0"), 8) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); h.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); h.addView(tv("${dfmt("yyyy/MM/dd HH:mm:ss", System.currentTimeMillis())}", 10.5f, false, muted)); c.addView(h); c.addView(tv(mem, 14.5f, false, text).apply { setPadding(0, dp(10), 0, dp(6)) }); c.addView(tv("删除", 12f, true, Color.parseColor("#E5484D")).apply { setPadding(0, dp(4), 0, 0); setOnClickListener { if (idx >= 0) { memories.removeAt(idx); saveAll(); render() } } }); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            2 -> {
                body.addView(tv("项目档案", 16.5f, true, text).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("按需检索的工作区文档，超限时自动归档。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("$kb KB / 10.0 MB", false) {}, LinearLayout.LayoutParams(-2, -2))
                val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.setPadding(0, dp(12), 0, 0); val c1 = cardView(14); c1.addView(tv("活跃档案", 12f, false, muted)); c1.addView(tv("${sessions.size}", 24f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); c1.addView(tv("近场检索范围", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); val c2 = cardView(14); c2.addView(tv("归档", 12f, false, muted)); c2.addView(tv("0", 24f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); c2.addView(tv("不占活跃容量", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); sr.addView(c1, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(6) }); sr.addView(c2, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(6) }); body.addView(sr)
                val cap = cardView(14); val pct = (kb.toDouble() / 10240.0 * 100).coerceIn(0.0, 100.0); cap.addView(tv("活跃容量", 12f, false, muted)); cap.addView(tv("${"%.1f".format(pct)}%", 21f, true), LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) }); val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply { max = 1000; progress = (pct * 10).toInt() }; cap.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) }); cap.addView(tv("按实际 UTF-8 文件大小计算", 11.5f, false, muted).apply { setPadding(0, dp(8), 0, 0) }); body.addView(cap, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val searchRow = LinearLayout(this); searchRow.orientation = LinearLayout.HORIZONTAL; searchRow.gravity = Gravity.CENTER_VERTICAL; searchRow.addView(edit("搜索档案…", archiveSearch), LinearLayout.LayoutParams(0, -2, 1f)); searchRow.addView(pill("检索", false) { val f = (searchRow.getChildAt(0) as EditText).text.toString(); archiveSearch = f; render() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); body.addView(searchRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
                val list = sessions.filter { archiveSearch.isBlank() || it.title.contains(archiveSearch, true) || it.msgs.any { m -> m.content.contains(archiveSearch, true) } }.sortedByDescending { it.updated }
                list.forEach { ss -> val last = ss.msgs.lastOrNull { it.content.isNotBlank() }?.content ?: "暂无消息"; val bytes = ss.msgs.sumOf { (it.content.length + it.reasoning.length).toLong() * 2 }; val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.addView(tv(ss.title, 14f, true), LinearLayout.LayoutParams(0, -2, 1f)); h.addView(tv(dfmt("yyyy/MM/dd", ss.updated), 11f, false, muted)); c.addView(h); c.addView(tv(last.replace("\n", " ").take(110), 12f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) }); c.addView(tv("${"%.1f".format(bytes / 1024.0)} KB", 11f, false, muted)); c.setOnClickListener { currentId = ss.id; page = 0; chatTab = 0; render() }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            3 -> {
                body.addView(tv("记忆空间", 16.5f, true, text).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("由 Mnemon Native 或第三方 Provider 承载的长期记忆；已激活的空间参与召回。", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("仅可切换激活状态", false) {}, LinearLayout.LayoutParams(-2, -2))
                val br = LinearLayout(this); br.orientation = LinearLayout.HORIZONTAL; br.setPadding(0, dp(12), 0, dp(4)); br.addView(btn("存入记忆", true) { addMemoryDialog() }, LinearLayout.LayoutParams(0, -2, 1f)); br.addView(btn("空间策略", false) { AlertDialog.Builder(this@MainActivity).setTitle("空间策略").setMessage("本机记忆空间参与每轮对话召回；超出 10 MB 自动归档策略仅桌面端 dsh-mnemon 支持。").setPositiveButton("知道了", null).show() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); body.addView(br)
                hTabs(body, listOf("概览", "检索", "内容", "实体"), 0) { }
                body.addView(tv("记忆空间目录", 14.5f, true).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("点击卡片检查连接，开关决定它是否参与召回。", 12f, false, muted).apply { setPadding(dp(2), dp(4), 0, dp(8)) }); body.addView(pill("${if (spaceOn) memories.size else 0} / ${memories.size} 已激活", false) {}, LinearLayout.LayoutParams(-2, -2))
                if (memories.isEmpty()) { val e = cardView(16); val er = LinearLayout(this); er.orientation = LinearLayout.HORIZONTAL; er.gravity = Gravity.CENTER_VERTICAL; er.addView(tv("◇", 24f, false, muted), LinearLayout.LayoutParams(dp(40), -2)); val ec = LinearLayout(this); ec.orientation = LinearLayout.VERTICAL; ec.addView(tv("还没有记忆空间", 15f, true)); ec.addView(tv("创建第一个记忆空间并写入稳定上下文后，它会出现在这里。", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); er.addView(ec, LinearLayout.LayoutParams(0, -2, 1f)); e.addView(er); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) }) }
                else { val c = cardView(14); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.gravity = Gravity.CENTER_VERTICAL; hr.addView(tv("◈ 本机记忆空间", 15f, true), LinearLayout.LayoutParams(0, -2, 1f)); val sw = Switch(this); sw.isChecked = spaceOn; sw.setOnCheckedChangeListener { _, v -> spaceOn = v; render() }; hr.addView(sw); c.addView(hr); c.addView(tv("${memories.size} 条 · 最后更新 ${dfmt("MM-dd HH:mm", System.currentTimeMillis())}", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) }); memories.take(4).forEach { m -> c.addView(tv("• ${m.take(80)}", 12.5f).apply { setPadding(0, dp(6), 0, 0) }) }; body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
            else -> {
                body.addView(tv("技能管理", 16.5f, true, text).apply { setPadding(dp(2), dp(12), 0, 0) }); body.addView(tv("DSH 技能的管理与自进化", 12.5f, false, muted).apply { setPadding(dp(2), dp(6), 0, dp(8)) }); body.addView(pill("只读", false) {}, LinearLayout.LayoutParams(-2, -2))
                hTabs(body, listOf("技能", "进化", "评测", "市场", "回收站"), 0) { }
                val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.gravity = Gravity.CENTER_VERTICAL; sr.setPadding(0, dp(12), 0, dp(4)); sr.addView(edit("搜索技能", ""), LinearLayout.LayoutParams(0, -2, 1f)); sr.addView(pill("＋ 新建", false) { AlertDialog.Builder(this@MainActivity).setTitle("新建技能").setMessage("技能创建请在「技能中枢」页使用「新建技能」，或桌面端使用 skill-creator 生成 SKILL.md。").setPositiveButton("去技能中枢") { _, _ -> page = 4; render() }.setNegativeButton("关闭", null).show() }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); body.addView(sr)
                SKILLS.forEach { (n, d) -> val c = cardView(14); val h = LinearLayout(this); h.orientation = LinearLayout.HORIZONTAL; h.gravity = Gravity.CENTER_VERTICAL; val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv(n, 14.5f, true)); cc.addView(tv(d, 12f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); h.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); val sw = Switch(this); sw.isChecked = skills.contains(n); sw.setOnCheckedChangeListener { _, v -> if (v) skills.add(n) else skills.remove(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply() }; h.addView(sw); c.addView(h); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            }
        }
    }
    private fun renderSkills(body: LinearLayout) {
                val act = LinearLayout(this); act.orientation = LinearLayout.HORIZONTAL; act.gravity = Gravity.CENTER_VERTICAL; act.setPadding(dp(2), dp(2), dp(2), dp(4))
        val cnt = tv("已启用 ${skills.size} / 共 ${allSkillItems().size} · 本机技能清单", 11.5f, false, muted); act.addView(cnt, LinearLayout.LayoutParams(0, -2, 1f))
        act.addView(tv("帮助", 11.5f, true, muted).apply { setPadding(dp(8), dp(5), dp(8), dp(5)); setOnClickListener { AlertDialog.Builder(this@MainActivity).setTitle("技能中枢帮助").setMessage("技能启用后，其说明会注入系统提示词，帮助模型了解可用能力。桌面端支持完整技能执行（文件/终端/Office 等），Android 端提供清单管理与提示词注入。").setPositiveButton("知道了", null).show() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(4) })
        act.addView(tv("＋ 新建技能", 11.5f, true, Color.WHITE).apply { isSingleLine = true; includeFontPadding = false; setPadding(dp(11), dp(6), dp(11), dp(6)); background = round(accent, 100); setOnClickListener { haptic(it); createSkillDialog() } }, LinearLayout.LayoutParams(-2, -2)); body.addView(act)
        hTabs(body, listOf("通用", "工作区", "市场", "回收站"), skillHubTab) { skillHubTab = it; render() }
        if (skillHubTab != 0) { val c = cardView(); c.addView(tv(listOf("通用", "工作区", "市场", "回收站")[skillHubTab], 16f, true)); c.addView(tv(when (skillHubTab) { 1 -> "当前工作区：${cur().workspace} · 工作区技能来自桌面端项目目录。"; 2 -> "技能市场需在桌面端 skill-hub 插件中浏览安装；Android 端可在「插件 → 社区插件市场」搜索插件。"; else -> "回收站为空，没有已删除技能。" }, 12.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); return }
        val chips = LinearLayout(this); chips.orientation = LinearLayout.HORIZONTAL; chips.setPadding(0, dp(4), 0, dp(6))
        listOf("全部", "来源", "目录", "角色").forEachIndexed { i, n -> val sel = skillFilterMode == i; chips.addView(tv(n, 11.5f, sel, if (sel) accent else muted).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = if (sel) round(soft, 100) else null; setOnClickListener { skillFilterMode = i; render() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(2) }) }
        chips.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); chips.addView(tv("搜索", 11.5f, false, muted).apply { isSingleLine = true; includeFontPadding = false; setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(card, 100, stroke); setOnClickListener { val e = edit("搜索技能名称或说明"); val w = LinearLayout(this@MainActivity).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }; AlertDialog.Builder(this@MainActivity).setTitle("搜索技能").setView(w).setPositiveButton("搜索") { _, _ -> skillQuery = e.text.toString().trim(); render() }.setNegativeButton("清除") { _, _ -> skillQuery = ""; render() }.show() } }); chips.addView(tv(" 筛选", 12f, false, muted).apply { setPadding(dp(8), dp(7), dp(8), dp(7)); background = round(if (dark) 0xFF2A3040.toInt() else 0xFFF0F2F7.toInt(), 100); setOnClickListener { pickChoice("筛选技能", listOf("全部技能", "已启用", "未启用"), "全部技能") { v -> skillFilter = when (v) { "已启用" -> 1; "未启用" -> 2; else -> 0 }; render() } } }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); body.addView(chips)
        if (skillFilterMode == 3) {
            val roleCard = LinearLayout(this); roleCard.orientation = LinearLayout.HORIZONTAL; roleCard.gravity = Gravity.CENTER_VERTICAL; roleCard.setPadding(dp(16), dp(14), dp(12), dp(14)); roleCard.background = round((if (dark) 0xFF222836 else 0xFFF3F5F9).toInt(), 18, stroke)
            val re = edit("角色名", roleName); re.background = null; re.textSize = 16f * fontScale; re.setPadding(0, dp(6), dp(8), dp(6)); re.addTextChangedListener(object : android.text.TextWatcher { override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) { roleName = s.toString() }; override fun afterTextChanged(s: android.text.Editable?) {} }); roleCard.addView(re, LinearLayout.LayoutParams(0, -2, 1f))
            roleCard.addView(tv("新建角色", 13f, true, Color.WHITE).apply { gravity = Gravity.CENTER; setPadding(dp(14), dp(12), dp(14), dp(12)); background = round((if (roleName.isBlank()) (if (dark) 0xFF3E4C66 else 0xFFA9C2F4).toInt() else accent), 12); setOnClickListener { if (roleName.isBlank()) toast("请输入角色名") else { roleAdded = true; toast("已新建角色：$roleName（0 个技能）"); render() } } }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); body.addView(roleCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
            if (roleAdded && roleName.isNotBlank()) { val rc = cardView(14); val hr = LinearLayout(this); hr.orientation = LinearLayout.HORIZONTAL; hr.gravity = Gravity.CENTER_VERTICAL; hr.addView(tv("◇ $roleName", 14f, true), LinearLayout.LayoutParams(0, -2, 1f)); hr.addView(tv("0 个技能", 11.5f, false, muted)); rc.addView(hr); rc.addView(tv("该角色尚未编入技能，可从下方技能中分配。", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); body.addView(rc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
            val fold = LinearLayout(this); fold.orientation = LinearLayout.VERTICAL; fold.setPadding(dp(14), dp(14), dp(14), dp(14)); fold.background = round(card, 16, stroke)
            val fh = LinearLayout(this); fh.orientation = LinearLayout.HORIZONTAL; fh.gravity = Gravity.CENTER_VERTICAL; fh.addView(tv(if (roleOpen) "⌄" else "›", 16f, true, muted)); fh.addView(tv("  未编入角色 · ${SKILLS.size}", 14f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); fold.addView(fh)
            if (roleOpen) SKILLS.forEach { (n, d) -> val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(2), dp(10), dp(2), dp(4)); r.addView(tv(n, 13f, true), LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv(if (skills.contains(n)) "已启用" else "只读", 10.5f, false, muted).apply { setPadding(dp(8), dp(4), dp(8), dp(4)); background = round((if (dark) 0xFF2A3040 else 0xFFF0F2F7).toInt(), 100) }); fold.addView(r); fold.addView(tv(d, 11f, false, muted).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }) }
            fold.setOnClickListener { roleOpen = !roleOpen; render() }; body.addView(fold, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
            val chars0 = SKILLS.sumOf { it.first.length + it.second.length }; body.addView(tv("技能清单 $chars0 字符 ≈ ${(chars0 * 0.33).toInt()} 个代币 · ${SKILLS.size} 个技能", 12f, false, muted).apply { setPadding(dp(4), dp(16), 0, 0) }); return
        }
        val list = allSkillItems().map { it.name to it.desc }.filter { (skillQuery.isBlank() || it.first.contains(skillQuery, true) || it.second.contains(skillQuery, true)) && (skillFilter == 0 || (skillFilter == 1 && skills.contains(it.first)) || (skillFilter == 2 && !skills.contains(it.first))) }
        val group = cardView(10); group.background = round(card, 16, stroke)
        val gh = LinearLayout(this); gh.orientation = LinearLayout.HORIZONTAL; gh.gravity = Gravity.CENTER_VERTICAL; gh.setPadding(dp(4), dp(6), dp(4), dp(4)); gh.addView(tv("${listOf("个人", "按来源", "按目录")[skillFilterMode]} · ${list.size}", 12f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); group.addView(gh)
        if (list.isEmpty()) group.addView(tv("没有匹配的技能，点击「新建技能」添加。", 13f, false, muted).apply { setPadding(dp(10), dp(12), dp(10), dp(14)) })
        list.forEachIndexed { idx, (n, d) -> val on = skills.contains(n); val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(10), dp(8), dp(8), dp(8))
            val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL; tr.addView(tv(n, 13.5f, true)); cc.addView(tr); cc.addView(tv(d, 11.5f, false, muted).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(2), 0, 0) }); row.addView(cc, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(8) })
            val isReadonly = SKILLS.any { it.first == n }
            row.addView(m3Switch(on) { v -> if (v) skills.add(n) else skills.remove(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() })
            row.setOnLongClickListener { val dlg = AlertDialog.Builder(this@MainActivity).setTitle(n).setMessage("$d\n\n状态：${if (on) "已启用" else "未启用"}（${if (isReadonly) "内置技能" else "自定义技能"}）。长按可查看详情并删除自定义技能。").setPositiveButton("关闭", null).setNeutralButton(if (on) "停用" else "启用") { _, _ -> if (on) skills.remove(n) else skills.add(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() }; if (!isReadonly) dlg.setNegativeButton("删除") { _, _ -> customSkills.removeAll { it.first == n }; skills.remove(n); saveExtras(); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render(); toast("已删除自定义技能") }; dlg.show(); true }
            row.setOnClickListener { haptic(it); if (on) skills.remove(n) else skills.add(n); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); render() }
            group.addView(row); if (idx < list.size - 1) { val line = View(this); line.setBackgroundColor(stroke); group.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(4), 0, dp(4), 0) }) } }
        body.addView(group, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        val chars = allSkillItems().sumOf { it.name.length + it.desc.length }; body.addView(tv("技能清单 $chars 字符 ≈ ${(chars * 0.33).toInt()} 个代币 · ${skills.size} 个技能", 12f, false, muted).apply { setPadding(dp(4), dp(16), 0, 0) })
    }
    private fun createSkillDialog(after: (() -> Unit)? = null) {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(20), dp(8), dp(20), dp(2)); val n = edit("技能名称，如：面试准备"); val d = edit("技能说明（会注入系统提示词，告诉模型怎么做）", "", true); col.addView(n, LinearLayout.LayoutParams(-1, -2)); col.addView(d, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        AlertDialog.Builder(this@MainActivity).setTitle("创建技能").setView(col).setPositiveButton("保存") { _, _ ->
            val name = n.text.toString().trim(); val desc = d.text.toString().trim().ifBlank { "按用户要求完成「$name」相关任务" }
            if (name.isEmpty()) { toast("技能名称不能为空"); return@setPositiveButton }
            if (allSkillItems().any { it.name == name }) { toast("已有同名技能"); return@setPositiveButton }
            customSkills.add(name to desc); skills.add(name); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); saveExtras()
            val s = cur(); s.skillName = name; s.skillDesc = desc; saveAll(); skillCat = "自定义"; render(); toast("已创建并应用到当前会话：$name"); after?.invoke()
        }.setNegativeButton("取消", null).show()
    }
    private fun renderMore(body: LinearLayout) {
        fun group(title: String, items: List<Triple<String, String, Pair<String, () -> Unit>>>) {
            sectionLabel(body, title)
            val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL; c.background = round(card, 16, stroke)
            items.forEachIndexed { i, (t, d, icfn) ->
                val (ic, fn) = icfn
                val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(10), dp(8), dp(10), dp(8))
                r.addView(icon(ic, 15, text, tint), LinearLayout.LayoutParams(dp(30), dp(30)))
                val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(10), 0, dp(6), 0)
                col.addView(tv(t, 13.5f, true, text)); col.addView(tv(d, 11f, false, muted).apply { setPadding(0, dp(1), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
                r.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(icon("chevron", 12, muted), LinearLayout.LayoutParams(dp(17), dp(17)))
                r.setOnClickListener { haptic(it); fn() }; c.addView(r)
                if (i < items.size - 1) { val line = View(this); line.setBackgroundColor(stroke); c.addView(line, LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(50), 0, dp(10), 0) }) }
            }
            body.addView(c, LinearLayout.LayoutParams(-1, -2))
        }
        group("对话与工具", listOf(
            Triple("智能体", "按角色开新会话并注入系统提示词", "wand" to { page = 9; render() }),
            Triple("私密聊天", "只存在运行内存中，不写入历史与记忆，退出即销毁", "private" to { enterPrivate() })))
        group("模型与应用", listOf(
            Triple("上下文", "查看下一次请求真实的上下文构成与 token 估算", "chart" to { page = 3; render() }),
            Triple("记忆", "管理本机长期记忆与注入开关", "memory" to { page = 5; render() }),
            Triple("插件与社区市场", "本机可执行插件开关，以及官方/社区插件目录", "grid" to { page = 1; pluginMarketOpen = true; render() }),
            Triple("模型与 API 设置", "Base URL、API Key、模型、主题与动态取色", "settings" to { page = 7; render() })))
        group("数据与支持", listOf(
            Triple("导出全部会话日志", "生成 Markdown 并复制到剪贴板", "send" to { exportAll() }),
            Triple("关于与反馈", "版本信息、反馈邮件", "chat" to { feedback() })))
        val exit = tv("退出软件", 13.5f, true, if (dark) Color.parseColor("#FF8A8A") else Color.parseColor("#D64545")).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, dp(10)); background = round(card, 14, stroke); setOnClickListener { finishAffinity() } }
        body.addView(exit, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        body.addView(tv("DeepSeek Harness Android $VERSION · 本机直连，无网页壳", 10.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(12), 0, dp(6)) })
    }
    // ---------- 6.8.0 智能体 / 收藏 ----------
    private fun renderAgents(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(4), dp(4), dp(2), dp(4))
        head.addView(tv("选择角色后开新会话并注入系统提示词 · 长按可管理", 11.5f, false, muted), LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(tv("＋ 新建", 11.5f, true, Color.WHITE).apply { isSingleLine = true; includeFontPadding = false; setPadding(dp(12), dp(6), dp(12), dp(6)); background = round(accent, 100); setOnClickListener { haptic(it); newAgentDialog() } }, LinearLayout.LayoutParams(-2, -2)); body.addView(head)
        val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.gravity = Gravity.CENTER_VERTICAL; sr.background = round(card, 14, stroke); sr.setPadding(dp(12), dp(0), dp(10), dp(0))
        sr.addView(icon("search", 15, muted), LinearLayout.LayoutParams(dp(20), dp(20)))
        val se = edit("搜索智能体名称或能力", agentQuery); se.background = null; se.setTextSize(13f * fontScale); se.minHeight = dp(30); se.setPadding(dp(8), dp(5), dp(8), dp(5)); se.addTextChangedListener(object : android.text.TextWatcher { override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) { agentQuery = s.toString() } override fun afterTextChanged(s: android.text.Editable?) {} })
        se.setOnEditorActionListener { _, _, _ -> agentQuery = se.text.toString().trim(); render(); true }; sr.addView(se, LinearLayout.LayoutParams(0, -2, 1f))
        sr.addView(tv("搜索", 12f, true, accent).apply { setPadding(dp(8), dp(8), dp(4), dp(8)); setOnClickListener { agentQuery = se.text.toString().trim(); render() } })
        body.addView(sr, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        val cats = listOf("全部", "推荐", "编程", "写作", "研究", "办公", "语言", "自定义")
        val csc = HorizontalScrollView(this); csc.isHorizontalScrollBarEnabled = false; val crow = LinearLayout(this); crow.orientation = LinearLayout.HORIZONTAL; crow.setPadding(0, dp(10), 0, dp(4))
        cats.forEach { cat -> crow.addView(pill(cat, agentCat == cat) { agentCat = cat; render() }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) }) }
        csc.addView(crow); body.addView(csc)
        val q = agentQuery.trim()
        val list = allAgents().filter { (agentCat == "全部" || it.cat == agentCat) && (q.isBlank() || it.name.contains(q, true) || it.desc.contains(q, true) || it.prompt.contains(q, true)) }
        if (list.isEmpty()) { val e = cardView(22); e.addView(tv("没有找到匹配的智能体", 14f, true, text).apply { gravity = Gravity.CENTER }); e.addView(tv("换个关键词，或点右上角「＋ 新建」创建自己的角色。", 12f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) }); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
        list.forEach { g ->
            val c = cardView(14)
            val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL
            top.addView(icon(g.icon, 24, accent, soft), LinearLayout.LayoutParams(dp(48), dp(48)))
            val tc = LinearLayout(this); tc.orientation = LinearLayout.VERTICAL; tc.setPadding(dp(12), 0, 0, 0)
            val nr = LinearLayout(this); nr.orientation = LinearLayout.HORIZONTAL; nr.gravity = Gravity.CENTER_VERTICAL; nr.addView(tv(g.name, 15.5f, true, text)); nr.addView(tv(g.cat, 10.5f, true, accent).apply { setPadding(dp(7), dp(3), dp(7), dp(3)); background = round(soft, 100) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) }); tc.addView(nr)
            tc.addView(tv(g.desc, 12.5f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); top.addView(tc, LinearLayout.LayoutParams(0, -2, 1f)); c.addView(top)
            g.examples.forEach { ex ->
                val er = LinearLayout(this); er.orientation = LinearLayout.HORIZONTAL; er.gravity = Gravity.CENTER_VERTICAL; er.setPadding(dp(10), dp(7), dp(10), dp(7)); er.background = round(tint, 12)
                er.addView(tv("“", 16f, true, muted), LinearLayout.LayoutParams(dp(16), -2)); er.addView(tv(ex, 12f, false, text), LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(3) }); er.addView(tv("→", 13f, true, muted))
                er.setOnClickListener { haptic(it); startAgent(g, ex) }; c.addView(er, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
            }
            c.setOnLongClickListener { if (g.custom) { deleteAgentDialog(g) } else { toast("内置智能体：${g.name}") }; true }
            body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
        body.addView(tv("长按自定义智能体可删除；智能体设定会随会话保存，并在每次请求时作为系统提示词追加。", 11f, false, muted).apply { setPadding(dp(4), dp(14), 0, 0) })
    }
    private fun startAgent(g: AgentItem, example: String) {
        newSession(currentProject, title = g.name, agentName = g.name, agentPrompt = g.prompt)
        page = 0; chatTab = 0; render()
        inputBox?.setText(example); inputBox?.setSelection(example.length)
        toast("已进入智能体「${g.name}」，可修改问题后发送")
    }
    private fun newAgentDialog() {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), dp(2)) }
        val name = edit("名称，如：周报助手"); val desc = edit("一句话说明能力"); val prompt = edit("系统提示词（角色设定、输出要求）", "", true); val ex1 = edit("示例问题 1（可选）"); val ex2 = edit("示例问题 2（可选）")
        listOf(name, desc, prompt, ex1, ex2).forEachIndexed { i, e -> col.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = if (i == 0) 0 else dp(8) }) }
        AlertDialog.Builder(this).setTitle("新建智能体").setView(col).setPositiveButton("保存") { _, _ ->
            val n = name.text.toString().trim(); if (n.isEmpty()) { toast("名称不能为空"); return@setPositiveButton }
            if (allAgents().any { it.name == n }) { toast("已有同名智能体"); return@setPositiveButton }
            val exs = listOf(ex1.text.toString().trim(), ex2.text.toString().trim()).filter { it.isNotEmpty() }.ifEmpty { listOf("开始使用「$n」") }
            customAgents.add(AgentItem(n, desc.text.toString().trim().ifBlank { "自定义智能体" }, prompt.text.toString().trim().ifBlank { "你是一个名为「$n」的 AI 助手，请按用户要求可靠地完成任务。" }, "自定义", "sparkle", exs, true))
            saveAgents(); agentCat = "全部"; render(); toast("已创建智能体：$n")
        }.setNegativeButton("取消", null).show()
    }
    private fun deleteAgentDialog(g: AgentItem) {
        AlertDialog.Builder(this).setTitle("删除智能体").setMessage("确定删除自定义智能体「${g.name}」？已创建的会话不受影响，只是后续不再注入该角色提示词。").setPositiveButton("删除") { _, _ -> customAgents.removeAll { it.name == g.name }; saveAgents(); render(); toast("已删除智能体") }.setNegativeButton("取消", null).show()
    }
    private fun renderFavorites(body: LinearLayout) {
        val items = ArrayList<Triple<Session, Int, Msg>>(); sessions.filter { !it.isPrivate }.forEach { s -> s.msgs.forEachIndexed { i, m -> if (m.fav) items.add(Triple(s, i, m)) } }
        val head = LinearLayout(this); head.orientation = LinearLayout.VERTICAL; head.setPadding(dp(2), dp(8), dp(2), dp(6)); head.addView(tv("收藏", 21f, true, text)); head.addView(tv("共 ${items.size} 条收藏消息；在回复下方点「收藏」即可加入这里", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); body.addView(head)
        if (items.isEmpty()) { val e = cardView(24); e.addView(icon("star", 30, muted), LinearLayout.LayoutParams(dp(44), dp(44)).apply { gravity = Gravity.CENTER_HORIZONTAL }); e.addView(tv("还没有收藏", 15f, true, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) }); e.addView(tv("在任意回复下方点「收藏」，重要回答会汇总在这里，方便随时回看。", 12.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) }); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); return }
        items.sortedByDescending { it.third.ts }.forEach { (s, idx, m) ->
            val c = cardView(14)
            val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL; top.addView(tv(if (m.role == "user") "用户提问" else "智能回复", 11f, true, accent).apply { setPadding(dp(7), dp(3), dp(7), dp(3)); background = round(soft, 100) }); top.addView(tv("  ${s.title}", 12.5f, true, text).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, -2, 1f)); top.addView(tv(dfmt("MM-dd HH:mm", m.ts), 10.5f, false, muted)); c.addView(top)
            c.addView(tv(m.content, 13f, false, text).apply { setPadding(0, dp(9), 0, 0); maxLines = 5; ellipsize = android.text.TextUtils.TruncateAt.END })
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.setPadding(0, dp(10), 0, 0)
            r.addView(btn("打开会话", true) { currentId = s.id; page = 0; chatTab = 0; saveAll(); render() }, LinearLayout.LayoutParams(0, -2, 1f))
            r.addView(btn("取消收藏", false) { m.fav = false; saveAll(); render(); toast("已取消收藏") }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); c.addView(r)
            body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }
    private fun infoDialog(title: String, msg: String) { AlertDialog.Builder(this).setTitle(title).setMessage(msg).setPositiveButton("知道了", null).show() }
    private fun showSharedDialog() {
        val list = sessions.filter { sharedIds.contains(it.id) }
        if (list.isEmpty()) { infoDialog("已分享对话", "还没有标记为已分享的对话。\n\n在对话里点「分享」后，这里会列出对应会话，方便再次复制或取消分享标记。"); return }
        val names = list.map { it.title }.toTypedArray()
        AlertDialog.Builder(this).setTitle("已分享对话（本机标记）").setItems(names) { _, i ->
            val s = list[i]
            AlertDialog.Builder(this).setTitle(s.title).setItems(arrayOf("打开会话", "复制分享内容", "取消分享标记")) { _, k ->
                when (k) { 0 -> { currentId = s.id; page = 0; chatTab = 0; render() }; 1 -> copyText(sessionMarkdown(s)); else -> { sharedIds.remove(s.id); saveShared(); render(); toast("已取消分享标记") } }
            }.setNegativeButton("关闭", null).show()
        }.setNegativeButton("关闭", null).show()
    }
    private fun importMemoryDialog() {
        val e = edit("每行一条记忆，例如：回答尽量简洁，用中文", "", true)
        val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), dp(2)); addView(e, LinearLayout.LayoutParams(-1, -2)) }
        AlertDialog.Builder(this).setTitle("导入记忆").setMessage("粘贴文本会按行写入长期记忆；也可以选择本地 .txt / .md 文件。").setView(wrap)
            .setPositiveButton("导入文本") { _, _ -> val lines = e.text.toString().split('\n').map { it.trim().trimStart('-', '*', '•').trim() }.filter { it.isNotEmpty() }; var n = 0; lines.forEach { if (!memories.contains(it)) { memories.add(it); n++ } }; saveAll(); render(); toast("已导入 $n 条记忆") }
            .setNeutralButton("选择文件") { _, _ -> openMemoryFile() }.setNegativeButton("取消", null).show()
    }
    private fun confirmClearHistory() {
        AlertDialog.Builder(this).setTitle("清除全部会话").setMessage("将删除本机全部普通会话与标题，长期记忆、图片、收藏、智能体和 API 配置会保留。此操作不可撤销。").setPositiveButton("清除") { _, _ ->
            sessions.clear(); sharedIds.clear(); saveShared(); newSession(currentProject); page = 0; chatTab = 0; render(); toast("已清除全部会话")
        }.setNegativeButton("取消", null).show()
    }
    private fun renderSettings(body: LinearLayout) {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        fun settingRow(c: LinearLayout, title: String, sub: String, action: () -> Unit) {
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(0, dp(7), 0, dp(7))
            val cc = LinearLayout(this); cc.orientation = LinearLayout.VERTICAL; cc.addView(tv(title, 13f, true, text)); if (sub.isNotEmpty()) cc.addView(tv(sub, 10.5f, false, muted).apply { setPadding(0, dp(1), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }); r.addView(cc, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(icon("chevron", 11, muted), LinearLayout.LayoutParams(dp(15), dp(15))); r.setOnClickListener { haptic(it); action() }; c.addView(r)
            val line = View(this); line.setBackgroundColor(stroke); c.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        }
        // 模型（对照官方桌面端 builtin-plugin-model/ModelsSection：账号行 + DeepSeek API 行 + 添加模型提供商）
        val signed = accountToken().isNotEmpty()
        val c = cardView()
        c.addView(tv("模型", 17f, true))
        c.addView(tv("填入各提供商的 API 密钥即可使用其模型。", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(2)) })
        val green = Color.parseColor(if (dark) "#4ADE80" else "#22A559"); val redDot = Color.parseColor("#E5484D")
        fun providerRow(name: String, status: String, ok: Boolean, actionLabel: String, onAction: () -> Unit) {
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(0, dp(14), 0, dp(14))
            r.addView(tv(name, 14.5f, true, text))
            val dot = View(this); dot.background = round(if (ok) green else redDot, 100); r.addView(dot, LinearLayout.LayoutParams(dp(8), dp(8)).apply { leftMargin = dp(7); rightMargin = dp(6) })
            r.addView(tv(status, 11.5f, false, if (ok) green else redDot), LinearLayout.LayoutParams(0, -2, 1f))
            r.addView(tv(actionLabel, 12f, true, text).apply { setPadding(dp(14), dp(6), dp(14), dp(6)); background = round(card, 10, stroke); setOnClickListener { haptic(it); onAction() } }, LinearLayout.LayoutParams(-2, -2))
            c.addView(r)
            val line = View(this); line.setBackgroundColor(stroke); c.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        }
        providerRow("DeepSeek 账号", if (signed) "已登录" else "未登录", signed, if (signed) "管理" else "登录") { if (!signed) startAccountLogin() else accountManageDialog() }
        if (signed) {
            c.addView(tv(displayAccountName(accountContact()) + (if (accountBalance().isNotBlank()) " · 余额 ${accountBalance()}" else "") + " · 由内置官方 DSH 运行时按账号额度执行", 10.8f, false, muted).apply { setPadding(0, 0, 0, dp(8)) })
        }
        val defKey = p.getString("key", "")?.trim().orEmpty()
        providerRow("DeepSeek API", if (defKey.isNotEmpty()) "已配置 API 密钥" else "未配置 API Key", defKey.isNotEmpty(), "编辑") { apiExpanded = !apiExpanded; render() }
        if (apiExpanded) {
            fun field(label: String, value: String, hint: String, pw: Boolean = false): EditText { c.addView(tv(label, 11.5f, true, muted).apply { setPadding(0, dp(7), 0, dp(3)) }); val e = edit(hint, value); if (pw) e.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; c.addView(e, LinearLayout.LayoutParams(-1, -2)); return e }
            val base = field("API 地址", p.getString("base", "https://api.deepseek.com/v1") ?: "", "https://api.deepseek.com/v1")
            val key = field("API 密钥", p.getString("key", "") ?: "", "输入 API 密钥", true)
            val custom = field("自定义模型 ID（可选，留空用所选模型）", p.getString("custom", "") ?: "", "deepseek-flash")
            val sys = field("自定义系统提示词（追加，可选）", p.getString("sys", "") ?: "", "例如：回答尽量简洁，用中文")
            val br = LinearLayout(this); br.orientation = LinearLayout.HORIZONTAL
            br.addView(btn("保存", true) { p.edit().putString("base", base.text.toString().trim()).putString("key", key.text.toString().trim()).putString("custom", custom.text.toString().trim()).putString("sys", sys.text.toString().trim()).apply(); toast("已保存到本机私有存储"); render() }, LinearLayout.LayoutParams(0, -2, 1f))
            br.addView(btn("清除 API 密钥", false) { p.edit().remove("key").apply(); toast("已清除 DeepSeek API 密钥"); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) })
            c.addView(br, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
            val line0 = View(this); line0.setBackgroundColor(stroke); c.addView(line0, LinearLayout.LayoutParams(-1, dp(1)).apply { topMargin = dp(10) })
        }
        if (endpoints.isNotEmpty()) {
            val ep = endpoints.getOrNull(activeEndpoint)
            c.addView(tv("已添加模型提供商：${endpoints.joinToString("、") { it.name }}" + (ep?.let { " · 当前使用 ${it.name}" } ?: ""), 10.8f, false, muted).apply { setPadding(0, dp(8), 0, dp(2)) })
        }
        val add = LinearLayout(this); add.orientation = LinearLayout.HORIZONTAL; add.gravity = Gravity.CENTER_VERTICAL; add.setPadding(dp(6), dp(12), dp(6), dp(12))
        add.addView(tv("＋", 17f, true, accent), LinearLayout.LayoutParams(-2, -2)); add.addView(tv("添加模型提供商", 13.5f, true, accent).apply { setPadding(dp(8), 0, 0, 0) }, LinearLayout.LayoutParams(0, -2, 1f)); add.addView(tv("OpenAI 兼容 / 自定义 API", 10.5f, false, muted)); add.setOnClickListener { haptic(it); pickService() }; c.addView(add)
        val lineAdd = View(this); lineAdd.setBackgroundColor(stroke); c.addView(lineAdd, LinearLayout.LayoutParams(-1, dp(1)).apply { topMargin = dp(2) })
        // 当前模型 / 推理等级（对照桌面端底部 1214 DeepSeek-V4.1-Flash High）
        val mr = LinearLayout(this); mr.orientation = LinearLayout.HORIZONTAL; mr.gravity = Gravity.CENTER_VERTICAL; mr.setPadding(0, dp(14), 0, dp(14))
        val midNow = if (autoModel || customModelId.isNotBlank()) "" else allModels().getOrNull(modelIdx)?.first.orEmpty()
        if (midNow == "deepseek-flash") { mr.addView(tv("1214", 11f, true, accent).apply { setPadding(dp(7), dp(3), dp(7), dp(3)); background = round(soft, 100) }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(8) }) }
        mr.addView(tv(if (midNow == "deepseek-flash") "DeepSeek-V4.1-Flash" else modelLabel(), 14f, true, text))
        mr.addView(tv(effortLabel(), 11.5f, false, muted).apply { setPadding(dp(8), 0, 0, 0) }, LinearLayout.LayoutParams(0, -2, 1f))
        mr.addView(icon("chevron", 11, muted), LinearLayout.LayoutParams(dp(15), dp(15))); mr.setOnClickListener { haptic(it); pickModel() }; c.addView(mr)
        val lineM = View(this); lineM.setBackgroundColor(stroke); c.addView(lineM, LinearLayout.LayoutParams(-1, dp(1)))
        val er = LinearLayout(this); er.orientation = LinearLayout.HORIZONTAL; er.gravity = Gravity.CENTER_VERTICAL; er.setPadding(0, dp(12), 0, dp(12))
        er.addView(tv("推理等级", 13f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); er.addView(tv(effortLabel(), 12f, false, muted).apply { setPadding(dp(8), 0, dp(8), 0) }); er.addView(icon("chevron", 11, muted), LinearLayout.LayoutParams(dp(15), dp(15))); er.setOnClickListener { haptic(it); pickEffort() }; c.addView(er)
        if (signed && apiKeyForCurrent().isNotEmpty()) {
            val lineS = View(this); lineS.setBackgroundColor(stroke); c.addView(lineS, LinearLayout.LayoutParams(-1, dp(1)))
            val sr = LinearLayout(this); sr.orientation = LinearLayout.HORIZONTAL; sr.gravity = Gravity.CENTER_VERTICAL; sr.setPadding(0, dp(12), 0, dp(12))
            val modeOn = preferAccount() && activeEndpoint == -1
            sr.addView(tv("当前认证方式", 13f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); sr.addView(tv(if (modeOn) "DeepSeek 账号" else serviceName(), 12f, false, muted).apply { setPadding(dp(8), 0, dp(8), 0) }); sr.addView(icon("chevron", 11, muted), LinearLayout.LayoutParams(dp(15), dp(15)))
            sr.setOnClickListener { p.edit().putBoolean("use_account", !modeOn).apply(); toast(if (!modeOn) "已切换为 DeepSeek 账号对话" else "已切换为 API Key / 自定义服务对话"); render() }; c.addView(sr)
        }
        body.addView(c)
        // 账号与数据
        val a = cardView(); a.addView(tv("账号与数据", 15f, true).apply { setPadding(0, dp(2), 0, dp(2)) })
        val totalTok = sessions.sumOf { sessionTokens(it) }
        settingRow(a, "本机账号与凭据", if (signed) "DeepSeek 账号：${displayAccountName(accountContact())} · 令牌仅保存在本机" else "未登录 DeepSeek 账号 · API Key 仅保存在本机") { infoDialog("本机账号与凭据", "DeepSeek Harness Android 支持两种凭据：\n\n· DeepSeek 账号：通过系统浏览器完成官方授权，账号令牌保存在本机私有存储；对话按账号余额/额度计费，不需要 API Key\n· API Key：可接入 OpenAI 兼容接口或其他模型，保存在本机\n· 会话、记忆、图片、收藏与智能体均只保存在本机应用私有目录\n· 在「DeepSeek 账号」卡片可登录/退出或切换当前认证方式") }
        settingRow(a, "上下文用量", "已累计约 ${if (totalTok > 1000000) "%.2fM".format(totalTok / 1000000.0) else if (totalTok > 1000) "%.1fk".format(totalTok / 1000.0) else "$totalTok"} 估算 tokens · 模型上下文窗口 1,048,576") { page = 3; render() }
        settingRow(a, "导入记忆", "从粘贴文本或 .txt / .md 文件按行导入长期记忆") { importMemoryDialog() }
        settingRow(a, "已分享对话", "本机共 ${sharedIds.size} 个标记") { showSharedDialog() }
        settingRow(a, "导出全部会话", "生成 Markdown 并复制到剪贴板") { exportAll() }
        settingRow(a, "清除全部会话", "删除本机普通会话，保留配置、记忆和收藏") { confirmClearHistory() }
        settingRow(a, "退出全部凭据", "退出 DeepSeek 账号并清除默认服务与全部自定义服务的 API Key") {
            AlertDialog.Builder(this).setTitle("退出全部凭据").setMessage("将退出本机保存的 DeepSeek 账号，并清除默认服务与全部自定义服务保存的 API Key，之后需要重新登录或填写才能继续对话。会话、记忆、收藏和图片不会被删除。").setPositiveButton("全部退出") { _, _ -> signOutAccount(); p.edit().remove("key").apply(); endpoints.forEachIndexed { i, e -> if (e.key.isNotBlank()) endpoints[i] = Endpoint(e.name, e.base, "") }; saveExtras(); toast("已退出 DeepSeek 账号并清除全部 API Key"); page = 7; render() }.setNegativeButton("取消", null).show()
        }
        body.addView(a, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 外观与主题
        val ap = cardView(); ap.addView(tv("外观与主题", 15f, true)); val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL
        listOf("light" to "浅色", "dark" to "深色", "system" to "跟随系统").forEachIndexed { i, (k, l) -> row.addView(pill(l, p.getString("theme", "system") == k) { p.edit().putString("theme", k).apply(); dark = when (k) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }; applyColors(); render() }, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i > 0) leftMargin = dp(6) }) }; ap.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val fontNames = listOf("小", "标准", "大", "特大"); val fontVals = listOf(0.9f, 1.0f, 1.12f, 1.25f)
        settingRow(ap, "字号大小", "当前：${fontNames[fontVals.indexOfFirst { kotlin.math.abs(it - fontScale) < 0.03f }.let { if (it < 0) 1 else it }]} · 调整后立即作用于全部文字") {
            pickChoice("字号大小", fontNames, fontNames[fontVals.indexOfFirst { kotlin.math.abs(it - fontScale) < 0.03f }.let { if (it < 0) 1 else it }]) { v -> val i = fontNames.indexOf(v).coerceAtLeast(0); fontScale = fontVals[i]; p.edit().putFloat("font_scale", fontScale).apply(); render() }
        }
        settingRow(ap, "Material You 动态取色（Android 12+）", if (p.getBoolean("dynamic", true)) "已开启 · 跟随系统壁纸与主题色" else "已关闭 · 使用 DeepSeek 蓝") { p.edit().putBoolean("dynamic", !p.getBoolean("dynamic", true)).apply(); applyColors(); render() }
        settingRow(ap, "触感反馈", if (p.getBoolean("haptic", true)) "已开启 · 点按胶囊与按钮有轻微反馈" else "已关闭") { p.edit().putBoolean("haptic", !p.getBoolean("haptic", true)).apply(); render() }
        ap.addView(tv("字体：思源黑体 Source Han Sans（随包内置） · 澎湃 4 / ColorOS 17 / One UI 9.5 风格大圆角分组卡片", 11f, false, muted).apply { setPadding(0, dp(10), 0, 0) }); body.addView(ap, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 语音与输入
        val v = cardView(); v.addView(tv("语音与输入", 15f, true))
        settingRow(v, "语音输入", "在输入框点麦克风，由系统语音识别服务实时转写") { infoDialog("语音输入", "用法：\n1. 在对话输入框点麦克风按钮\n2. 首次使用会申请麦克风权限\n3. 说话时文字会实时显示，点「说完了 · 停止」填入输入框\n\n音频由系统语音识别服务处理，不会保存到应用。") }
        settingRow(v, "自动朗读回复", if (autoTts) "已开启 · 每轮回复完成后自动朗读" else "已关闭 · 可在消息下方点「朗读」") { autoTts = !autoTts; p.edit().putBoolean("auto_tts", autoTts).apply(); render() }
        val rates = listOf("0.8x", "1.0x", "1.2x", "1.4x"); val rateVals = listOf(0.8f, 1.0f, 1.2f, 1.4f); val curRate = rateVals.indexOfFirst { kotlin.math.abs(it - ttsRate) < 0.02f }.let { if (it < 0) 1 else it }
        settingRow(v, "朗读语速", "当前：${rates[curRate]} · 使用系统 TextToSpeech") { pickChoice("朗读语速", rates, rates[curRate]) { rv -> val i = rates.indexOf(rv).coerceAtLeast(0); ttsRate = rateVals[i]; p.edit().putFloat("tts_rate", ttsRate).apply(); runCatching { tts?.setSpeechRate(ttsRate) }; render() } }
        settingRow(v, "测试系统朗读", "用系统 TextToSpeech 朗读一段示例文字") { toggleSpeak("test", "你好，这里是 DeepSeek Harness 语音朗读测试。") }
        body.addView(v, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 支持与关于
        val ab = cardView(); ab.addView(tv("支持与关于", 15f, true))
        settingRow(ab, "客服中心与帮助", "常用操作、功能入口与使用说明") { infoDialog("客服中心与帮助", "· 对话：输入框 ＋ 可添加图片/拍照/语音输入、插入代码块、查看斜杠命令；生成时输入栏右侧 ■ 可停止\n· 上下文：顶栏「上下文 ≈x%」查看下一次请求真实会发送的系统提示词、长期记忆和最近消息；可清理早期消息\n· 记忆：抽屉 → 记忆，管理本机长期记忆与注入开关；普通对话每轮自动带上\n· 插件：抽屉 → 插件，可开关本机真实执行的联网搜索 / 网页读取 / 长期记忆写入工具，模型在需要时自动调用；社区市场是只读目录\n· 智能体：抽屉 → 智能体，选择角色开新会话并注入系统提示词；可新建自定义智能体，长按删除\n· 私密聊天：顶栏帽子图标进入，只存在运行内存中，不写入历史与长期记忆，退出即销毁（内容仍发送到配置的接口）\n· 图片：选择系统图片或拍照，保存在应用私有目录，可附加到对话发给支持视觉的模型\n· 朗读：消息下方点朗读，或在设置里开启自动朗读、调整语速（系统 TextToSpeech）") }
        settingRow(ab, "功能改进建议", "通过邮件发送建议或问题反馈") { feedback() }
        settingRow(ab, "开源许可证", "Kotlin · Android SDK · 思源黑体") { infoDialog("开源许可证", "DeepSeek Harness Android 原生版使用以下组件：\n\n· Kotlin / kotlin-stdlib — Apache License 2.0\n· Android SDK / org.json — Android Open Source Project\n· 思源黑体 Source Han Sans — SIL Open Font License 1.1\n\n除登录页使用系统 WebView 承载 DeepSeek 官方授权页外，其余界面为原生 Android View，不使用 React Native 或网页壳。") }
        settingRow(ab, "使用条款与隐私政策", "本机存储与请求说明") { infoDialog("使用条款与隐私政策", "· 本应用为 DeepSeek Harness 的 Android 原生客户端，不提供模型服务本身\n· 你的 DeepSeek 账号令牌、API Key、Base URL 与系统提示词保存在本机私有存储；退出账号会清除默认服务与所有自定义服务的 Key\n· 对话内容、长期记忆与勾选的插件工具结果仅发送到你配置的模型接口；图片在附加发送时以 Base64 随请求发送\n· 私密聊天只保存在运行内存中，退出即销毁，不写入历史与长期记忆与插件写入；但仍会发送到你配置的模型接口\n· 清除全部会话只删除本机记录，不会删除模型服务商侧的记录") }
        settingRow(ab, "版本更新记录", "6.21.21 修复账号登录弹窗空白") { infoDialog("版本更新记录", "6.21.21（当前）\n· 修复 DeepSeek 账号登录弹窗空白：登录页容器改为在弹窗显示前创建，再加载 WebView 并显示加载状态/网络错误\n\n6.21.20\n· 错误卡片不再显示 ACCOUNT_QUOTA 等英文错误码，只保留中文提示\n\n6.21.19\n· 输入框上方新增会话状态栏：轮数/步数、token 用量/缓存命中、上下文占用圆环\n\n6.21.18\n· 消息下方操作栏默认隐藏，点击消息后才显示复制 / 重新生成 / 分享 / 朗读，再次点击收起\n· 底部输入框加高，扩大输入区域\n\n6.21.17\n· 消息下方操作只保留官方需要的：复制 / 重新生成 / 分享 / 朗读；移除赞、踩、收藏\n· 同时移除抽屉与更多页中的收藏入口\n\n6.21.16\n· 输入后发送胶囊改为官方亮蓝 #0266FF，不再跟随动态取色变灰\n\n6.21.15\n· 输入栏按官方移动端三态重做：空白时语音+加号、输入后加号+蓝色发送胶囊、运行中语音+停止；左侧改为直接拍照\n· 权限与模型胶囊移至输入框上方，保留官方三档权限与模型菜单\n\n6.21.14\n· 额度耗尽报错对齐桌面端：“本轮运行失败 当前请求的额度已用尽”（ACCOUNT_QUOTA）\n· 模型菜单新增“智能体团队协作”，默认关闭；二级面板可开启/关闭并同步官方运行时\n· 输入栏权限胶囊改为官方三档预设：仅可查看 / 工作区内修改 / 完全权限\n\n6.21.10\n· 移除桌面端没有且未生效的“形象设置（本机昵称）”\n\n6.21.9\n· 移除抽屉、更多页、菜单中桌面端没有的“图片与拍照”，图片统一从输入框 ＋ 添加\n\n6.21.8\n· 设置页模型面板按官方桌面端重做：DeepSeek 账号状态行、DeepSeek API（未配置/已配置 + 编辑）、添加模型提供商\n· 模型标识对齐桌面端：1214 · DeepSeek-V4.1-Flash · High，并单独显示推理等级\n\n6.21.7\n· 抽屉与设置显示已登录 DeepSeek 账号（邮箱/手机号脱敏）与真实账户余额\n· API Key / 其他模型设置默认折叠，仅需要时展开\n· 官方接口错误改为中文可读提示（余额不足不再显示原始 JSON）\n· 官方账号模型 ID deepseek-flash 明确显示为 DeepSeek-V4.1-Flash-1214（按官方 2026-12-14 文档）\n\n6.21.1\n· 登录页改为应用内官方 DeepSeek 授权页（手机号 / 邮箱 / 验证码 / 密码 / 微信等方式由官方页面提供），无需跳出 App 到系统浏览器\n· 模型显示明确版本：DeepSeek-V4.1-Flash-1214（接口模型 ID：deepseek-flash），避免误选旧快照\n\n6.21.0\n· 内置真实官方 DeepSeek Harness SDK 运行时：Node 24.24.0 + 裁剪后的官方 @deepseek-ai/dsh 0.3.0-rc.4（279 个官方包）\n· 账号对话改由官方 SDK stdio JSON-RPC 引擎执行，实时记录官方返回的 token 用量\n\n6.19.0\\n· DeepSeek 账号登录：对照官方 deepseek-account 实现 auth_init/auth_exchange + PKCE，系统浏览器授权后本机回环接收回调，令牌只存本机\n· 账号对话：携带 x-dsh-auth-token / x-client-platform / x-client-version 调用官方 api.deepseek.com/anthropic/v1/messages，无需填写 API Key\n· 账号模型目录：登录后 GET /models 拉取你账号可用的模型并写入模型选择器\n· 工具调用与思考：Anthropic Messages 流式解析 thinking/text/tool_use，本机插件工具按 tool_result 回传，最多 5 轮\n· API Key / 自定义 Base URL 保留，可在设置页切换认证方式或接入其他模型\n\\n" + "6.18.0\\n· 删除假功能：移除硬编码「联想/默认项目」项目工作区、假模式选择、无调度的自动化任务页、假技能中枢、假数据上下文洞察、记忆里的假 Provider/项目档案/记忆空间/技能管理\\n· 记忆：修正为真实本机存储，新增“注入长期记忆”开关，去掉每条记忆伪造的当前时间\\n· 上下文：重做为下一次请求真实会发送的系统提示词/长期记忆/最近消息构成与 token 估算，可清理早期消息\\n· 插件：新增 Android 本机可执行插件运行时——联网搜索、网页读取、长期记忆写入三个工具真实注册到 API tools 并执行，回复下方显示真实调用记录；官方桌面端插件清单改为只读参考，不再出现“安装”误导\\n· 交互修复：顶部记忆胶囊悬浮可拖动并记住位置；生成中可点 ■ 停止；未配 Key 不再清空输入；私密聊天打开照片不再被清空；退出账号清除全部服务 Key；拍照改为全尺寸原图\\n· 移除对话页重复的快速/深度切换与技能注入；帮助/隐私文案同步真实功能\\n\\n" + "6.17.1\\n· 实机状态栏/导航栏安全区、下拉箭头、单色鲸鱼、圆角浮层、深色模式修复") }
        settingRow(ab, "关于 DeepSeek Harness", "Android 原生版 $VERSION") { infoDialog("关于", "DeepSeek Harness Android 原生版\n版本 $VERSION（versionCode ${runCatching { packageManager.getPackageInfo(packageName, 0).versionCode }.getOrDefault(760)}）\n\n纯 Android View + Kotlin 实现，无网页壳。\n界面遵循大圆角分组卡片、低对比描边、Tonal 胶囊筛选与胶囊底部导航，支持浅色/深色主题与 Android 12+ 动态取色。") }
        body.addView(ab, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val foot = LinearLayout(this); foot.orientation = LinearLayout.HORIZONTAL; foot.setPadding(dp(4), dp(8), dp(4), 0); foot.addView(tv("版本 $VERSION · 思源黑体随包内置", 10.5f, false, muted)); body.addView(foot)
    }
    private fun buildDrawer(r: FrameLayout) {
        val dim = View(this); dim.setBackgroundColor(0x99000000.toInt()); dim.setOnClickListener { drawerOpen = false; render() }; r.addView(dim, FrameLayout.LayoutParams(-1, -1))
        val w = (resources.displayMetrics.widthPixels * 0.84f).toInt()
        val panel = LinearLayout(this); panel.orientation = LinearLayout.VERTICAL; panel.setBackgroundColor(bg); panel.setPadding(dp(12), dp(12) + sysTop, dp(10), dp(10) + maxOf(sysBottom, imeBottom))
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
        head.addView(tv("deepseek", 17f, true, text).apply { isSingleLine = true }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(8); gravity = Gravity.CENTER_VERTICAL })
        head.addView(tv("HARNESS", 10.5f, true, Color.WHITE).apply { gravity = Gravity.CENTER; setPadding(dp(7), dp(4), dp(7), dp(4)); background = round(Color.parseColor("#1A1D24"), 5) }, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.CENTER_VERTICAL })
        head.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)); head.addView(icon("search", 17, muted, 0) { searchDialog() }, LinearLayout.LayoutParams(dp(32), dp(32))); head.addView(icon("close", 15, muted, 0) { drawerOpen = false; render() }, LinearLayout.LayoutParams(dp(32), dp(32))); panel.addView(head)
        panel.addView(tv("＋ 新会话", 12.5f, true, Color.WHITE).apply { gravity = Gravity.CENTER; isSingleLine = true; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(accent, 14); setOnClickListener { haptic(it); newSession(); page = 0; chatTab = 0; drawerOpen = false; render() } }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(9) })
        val sv = ScrollView(this); sv.isVerticalScrollBarEnabled = false; val sc = LinearLayout(this); sc.orientation = LinearLayout.VERTICAL; sv.addView(sc)
        val navItems = listOf(Triple("插件", "grid", 1), Triple("上下文", "chart", 3), Triple("记忆", "memory", 5), Triple("智能体", "wand", 9), Triple("更多", "more", 6))
        navItems.forEach { (name, sym, p) -> val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(dp(8), dp(4), dp(8), dp(4))
            row.addView(icon(sym, 16, if (page == p) accent else muted), LinearLayout.LayoutParams(dp(22), dp(22)).apply { rightMargin = dp(8) }); row.addView(tv(name, 13f, page == p, if (page == p) accent else text), LinearLayout.LayoutParams(0, -2, 1f)); row.setOnClickListener { page = p; chatTab = 0; pluginMarketOpen = false; drawerOpen = false; render() }; sc.addView(row, LinearLayout.LayoutParams(-1, -2)) }
        sc.addView(tv("会话", 11.5f, true, muted).apply { setPadding(dp(8), dp(12), dp(8), dp(4)) })
        val ordered = sessions.sortedByDescending { it.updated }
        if (ordered.isEmpty()) sc.addView(tv("还没有会话，点上方「＋ 新会话」开始。", 12f, false, muted).apply { setPadding(dp(8), dp(8), dp(8), dp(12)) })
        var lastBucket = ""
        fun bucketOf(t: Long): String { val now = System.currentTimeMillis(); val d0 = dfmt("yyyyMMdd", now); val d1 = dfmt("yyyyMMdd", t); return when { d0 == d1 -> "今天"; now - t < 7 * 86400000L -> "近 7 天"; else -> "更早" } }
        ordered.forEach { s ->
            val bk = bucketOf(s.updated); if (bk != lastBucket) { lastBucket = bk; sc.addView(tv(bk, 11.5f, true, muted).apply { setPadding(dp(8), dp(10), dp(8), dp(4)) }) }
            val active = s.id == currentId && page == 0; val row = LinearLayout(this); row.orientation = LinearLayout.VERTICAL; row.setPadding(dp(10), dp(8), dp(9), dp(8)); row.background = round(if (active) soft else Color.TRANSPARENT, 12)
            val top = LinearLayout(this); top.orientation = LinearLayout.HORIZONTAL; top.gravity = Gravity.CENTER_VERTICAL; top.addView(tv(s.title, 13f, active, if (active) accent else text), LinearLayout.LayoutParams(0, -2, 1f)); if (sharedIds.contains(s.id)) top.addView(tv("已分享", 10f, true, muted).apply { setPadding(dp(6), dp(2), dp(6), dp(2)); background = round(card, 100, stroke); setPadding(dp(6), dp(2), dp(6), dp(2)) }); top.addView(tv("⋯", 15f, true, muted).apply { setPadding(dp(8), 0, dp(4), 0); setOnClickListener { sessionMenu(s) } }); row.addView(top)
            row.addView(tv("${if (s.agentName.isNotBlank()) "${s.agentName} · " else ""}${s.msgs.size} 条消息 · ${dfmt("MM-dd HH:mm", s.updated)}", 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
            row.setOnClickListener { currentId = s.id; page = 0; chatTab = 0; drawerOpen = false; saveAll(); render() }; row.setOnLongClickListener { sessionMenu(s); true }; sc.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) }) }
        sc.addView(View(this), LinearLayout.LayoutParams(-1, dp(10)))
        panel.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        val ex = LinearLayout(this); ex.orientation = LinearLayout.HORIZONTAL; ex.gravity = Gravity.CENTER_VERTICAL; ex.setPadding(dp(7), dp(8), dp(7), dp(8)); ex.addView(tv("⤓ 导出会话日志", 12.5f, true, muted), LinearLayout.LayoutParams(0, -2, 1f)); ex.setOnClickListener { exportCurrent() }; panel.addView(ex)
        val line = View(this); line.setBackgroundColor(stroke); panel.addView(line, LinearLayout.LayoutParams(-1, dp(1)))
        val acc = LinearLayout(this); acc.orientation = LinearLayout.HORIZONTAL; acc.gravity = Gravity.CENTER_VERTICAL; acc.setPadding(dp(7), dp(8), dp(7), dp(6))
        acc.addView(tv("DS", 10.5f, true, accent).apply { gravity = Gravity.CENTER; background = round(soft, 100) }, LinearLayout.LayoutParams(dp(30), dp(30)).apply { rightMargin = dp(9) })
        val accCol = LinearLayout(this); accCol.orientation = LinearLayout.VERTICAL
        val signedNow = accountToken().isNotEmpty()
        accCol.addView(tv(if (signedNow) displayAccountName(accountContact()) else "未登录", 13f, true, text).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
        accCol.addView(tv(if (signedNow) ("DeepSeek 账号" + (if (accountBalance().isNotBlank()) " · 余额 ${accountBalance()}" else "") + " · 账号与数据设置") else "API Key 私有保存 · 账号与数据设置", 10.5f, false, muted).apply { setPadding(0, dp(3), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
        acc.addView(accCol, LinearLayout.LayoutParams(0, -2, 1f).apply { rightMargin = dp(6) })
        acc.addView(icon("chevron", 13, muted), LinearLayout.LayoutParams(dp(18), dp(18)))
        acc.setOnClickListener { page = 7; drawerOpen = false; render() }; panel.addView(acc)
        r.addView(panel, FrameLayout.LayoutParams(w, -1, Gravity.START))
    }

    // ---------- dialogs/menus ----------
    private fun showOverflow(anchor: View) {
        val pm = PopupMenu(this, anchor)
        pm.menu.add("进入私密聊天"); pm.menu.add("复制会话为 Markdown"); pm.menu.add("下载 Session 日志"); pm.menu.add("复制 Session ID"); pm.menu.add("在应用中打开 / 分享"); pm.menu.add("设置"); pm.menu.add("反馈")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) {
            "进入私密聊天" -> enterPrivate()
            "复制会话为 Markdown" -> { copyText(sessionMarkdown(cur())); toast("已复制会话 Markdown") }
            "下载 Session 日志" -> downloadLog(); "复制 Session ID" -> { copyText(cur().id); toast("已复制 Session ID") }
            "在应用中打开 / 分享" -> { markShared(cur()); shareText(sessionMarkdown(cur())) }
            "设置" -> { page = 7; render() }; else -> feedback() }; true }; pm.show()
    }
    private fun sessionMenu(s: Session) {
        val pm = PopupMenu(this, root ?: return); pm.menu.add("打开会话"); pm.menu.add("重命名"); pm.menu.add("复制会话为 Markdown"); pm.menu.add("复制 Session ID"); pm.menu.add("删除会话")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) { "打开会话" -> { currentId = s.id; page = 0; drawerOpen = false }; "重命名" -> renameSession(s); "复制会话为 Markdown" -> copyText(sessionMarkdown(s)); "复制 Session ID" -> { copyText(s.id); toast("已复制 Session ID") }; "删除会话" -> { sessions.remove(s); if (currentId == s.id) { currentId = sessions.firstOrNull()?.id ?: "" }; if (sessions.isEmpty()) newSession(); saveAll() }; }; drawerOpen = false; render(); true }; pm.show()
    }
    private fun renameSession(s: Session) { val e = edit("会话名称", s.title); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }; AlertDialog.Builder(this@MainActivity).setTitle("重命名会话").setView(wrap).setPositiveButton("保存") { _, _ -> if (e.text.isNotBlank()) { s.title = e.text.toString().trim(); saveAll(); render() } }.setNegativeButton("取消", null).show() }
    private fun searchDialog() {
        val e = edit("搜索会话标题或内容"); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }
        AlertDialog.Builder(this@MainActivity).setTitle("搜索会话").setView(wrap).setPositiveButton("搜索") { _, _ -> val q = e.text.toString().trim(); if (q.isNotEmpty()) { val hit = sessions.firstOrNull { it.title.contains(q, true) || it.msgs.any { m -> m.content.contains(q, true) } }; if (hit != null) { currentId = hit.id; page = 0; drawerOpen = false; render() } else toast("没有匹配的会话") } }.setNegativeButton("取消", null).show()
    }
    private fun pickModel() {
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(18), dp(16), dp(18), dp(12))
        col.addView(tv("选择模型", 16.5f, true, text)); col.addView(tv(if (accountModels.isNotEmpty()) "账号模型目录来自你的 DeepSeek 账号（GET /models），也可指定自定义模型。" else "自动模式按档位选择内置模型，也可指定内置模型或自定义 OpenAI 兼容模型。", 11f, false, muted).apply { setPadding(0, dp(3), 0, 2) })
        var d: AlertDialog? = null
        fun row(title: String, sub: String, badge: String = "", sel: Boolean, onClick: () -> Unit, onLong: (() -> Unit)? = null) {
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(10), dp(7), dp(10), dp(7)); r.background = round(if (sel) soft else card, 13, if (sel) soft else stroke)
            val c = LinearLayout(this); c.orientation = LinearLayout.VERTICAL
            val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL; tr.addView(tv(title, 14f, true, if (sel) accent else text)); if (badge.isNotBlank()) tr.addView(tv(badge, 10f, true, accent).apply { setPadding(dp(6), dp(1), dp(6), dp(1)); background = round(soft, 100) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); c.addView(tr)
            c.addView(tv(sub, 11f, false, muted).apply { setPadding(0, dp(1), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }); r.addView(c, LinearLayout.LayoutParams(0, -2, 1f))
            if (sel) r.addView(icon("check", 15, accent), LinearLayout.LayoutParams(dp(22), dp(22)))
            r.setOnClickListener { haptic(it); onClick(); d?.dismiss() }
            if (onLong != null) r.setOnLongClickListener { onLong(); true }
            col.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(5) })
        }
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        col.addView(tv("自动模式", 12f, true, muted).apply { setPadding(dp(2), dp(4), 0, 0) })
        autoTierNames.forEachIndexed { t, n ->
            row(n, autoTierDescs[t], badge = listOf("v4-pro", "flash", "flash")[t], sel = autoModel && autoTier == t, onClick = { autoModel = true; autoTier = t; customModelId = ""; p.edit().putBoolean("auto_model", true).apply(); saveExtras(); render(); toast("已切换：自动·$n") })
        }
        val dv = View(this); dv.setBackgroundColor(stroke)
        col.addView(dv, LinearLayout.LayoutParams(-1, dp(1)).apply { topMargin = dp(12); bottomMargin = dp(2) })
        val descs = listOf("deepseek-flash · 图文理解，1,048,576 上下文，日常问答与写作", "deepseek-v4-pro · 复杂推理、知识与 Agent 编程，质量优先")
        val modelsNow = allModels()
        modelsNow.forEachIndexed { i, mo -> row(mo.second, descs.getOrElse(i) { mo.first + if (accountModels.isNotEmpty() && mo.first == "deepseek-v4-pro") " · 复杂推理、知识与 Agent 编程，质量优先" else " · 来自你的 DeepSeek 账号模型目录" }, badge = if (accountModels.isNotEmpty()) "账号" else "内置", sel = !autoModel && customModelId.isBlank() && modelIdx == i, onClick = { autoModel = false; customModelId = ""; modelIdx = i; p.edit().putBoolean("auto_model", false).putInt("model", i).apply(); saveExtras(); render(); toast("已切换：${mo.second}") }) }
        customModels.forEach { m -> row(m.name, "${m.desc.ifBlank { "自定义模型" }} · ${m.id}", badge = "自定义", sel = !autoModel && customModelId == m.id, onClick = { autoModel = false; customModelId = m.id; p.edit().putBoolean("auto_model", false).apply(); saveExtras(); render(); toast("已切换：${m.name}") }, onLong = { AlertDialog.Builder(this).setTitle("删除自定义模型").setMessage("确定删除「${m.name}」（${m.id}）？").setPositiveButton("删除") { _, _ -> customModels.removeAll { it.id == m.id }; if (customModelId == m.id) { customModelId = ""; modelIdx = 0 }; saveExtras(); render(); toast("已删除自定义模型") }.setNegativeButton("取消", null).show() }) }
        val add = LinearLayout(this); add.orientation = LinearLayout.HORIZONTAL; add.gravity = Gravity.CENTER_VERTICAL; add.setPadding(dp(12), dp(10), dp(12), dp(10)); add.addView(tv("＋", 18f, true, accent), LinearLayout.LayoutParams(-2, -2)); add.addView(tv("添加自定义模型", 14f, true, accent).apply { setPadding(dp(8), 0, 0, 0) }, LinearLayout.LayoutParams(0, -2, 1f)); add.addView(tv("名称 / 模型 ID / 说明", 11f, false, muted)); add.setOnClickListener { d?.dismiss(); addModelDialog() }; col.addView(add, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        col.addView(tv("长按自定义模型可删除；模型 ID 会直接作为请求的 model 字段，发送前请确认你的服务已部署该模型。", 10.5f, false, muted).apply { setPadding(dp(2), dp(6), dp(2), 0) })
        val sv = ScrollView(this); sv.addView(col)
        d = AlertDialog.Builder(this).setView(sv).create(); d.show()
        d.window?.setBackgroundDrawable(round(card, 20, stroke)); d.window?.setLayout((resources.displayMetrics.widthPixels * 0.90f).toInt(), (resources.displayMetrics.heightPixels * 0.70f).toInt())
    }
    private fun addModelDialog() {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), dp(2)) }
        val name = edit("显示名称，如：我的本地模型"); val id = edit("模型 ID（请求体 model 字段），如 deepseek-chat"); val desc = edit("说明（可选）：能力、适用场景")
        listOf(name, id, desc).forEachIndexed { i, e -> col.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = if (i == 0) 0 else dp(8) }) }
        AlertDialog.Builder(this).setTitle("添加自定义模型").setView(col).setPositiveButton("保存并选中") { _, _ ->
            val n = name.text.toString().trim(); val mid = id.text.toString().trim(); if (n.isEmpty() || mid.isEmpty()) { toast("名称和模型 ID 不能为空"); return@setPositiveButton }
            if (allModels().any { it.first == mid } || customModels.any { it.id == mid }) { toast("该模型 ID 已存在"); return@setPositiveButton }
            customModels.add(CustomModel(n.take(24), mid, desc.text.toString().trim())); customModelId = mid; autoModel = false; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean("auto_model", false).apply(); saveExtras(); render(); toast("已添加并选中模型：$n")
        }.setNegativeButton("取消", null).show()
    }
    private fun pickSkill() {
        var d: AlertDialog? = null
        val s = cur(); val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(18), dp(14), dp(18), dp(12))
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL
        head.addView(tv("选择技能", 16.5f, true, text), LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(tv("创建技能", 12f, true, accent).apply { setPadding(dp(12), dp(7), dp(12), dp(7)); background = round(soft, 100); setOnClickListener { d?.dismiss(); createSkillDialog { pickSkill() } } })
        head.addView(tv("×", 20f, true, muted).apply { setPadding(dp(14), dp(2), dp(4), dp(2)); setOnClickListener { d?.dismiss() } }); col.addView(head)
        val cats = listOf("推荐", "联网", "文件", "开发", "效率", "自定义")
        val csc = HorizontalScrollView(this); csc.isHorizontalScrollBarEnabled = false; val crow = LinearLayout(this); crow.orientation = LinearLayout.HORIZONTAL; crow.setPadding(0, dp(10), 0, dp(4))
        cats.forEach { cat -> val sel = skillCat == cat; crow.addView(tv(cat, 12.5f, sel, if (sel) accent else text).apply { setPadding(dp(12), dp(8), dp(12), dp(8)); background = if (sel) round(soft, 100) else round(card, 100, stroke); setOnClickListener { skillCat = cat; d?.dismiss(); pickSkill() } }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) }) }
        csc.addView(crow); col.addView(csc)
        val all = allSkillItems(); val list = if (skillCat == "推荐") all else all.filter { it.cat == skillCat }
        if (list.isEmpty()) col.addView(tv("该分类还没有技能，点右上角「创建技能」新建一个。", 12.5f, false, muted).apply { setPadding(dp(6), dp(20), dp(6), dp(20)) })
        val rows = LinearLayout(this); rows.orientation = LinearLayout.VERTICAL
        list.forEach { sk ->
            val on = s.skillName == sk.name; val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(4), dp(11), dp(4), dp(11))
            val ic = when (sk.cat) { "联网" -> "search"; "文件" -> "folder"; "开发" -> "code"; "效率" -> "clock"; "自定义" -> "edit"; else -> "wand" }
            r.addView(icon(ic, 18, if (on) accent else muted, if (on) soft else 0), LinearLayout.LayoutParams(dp(42), dp(42)).apply { rightMargin = dp(8) })
            val tc = LinearLayout(this); tc.orientation = LinearLayout.VERTICAL; tc.addView(tv(sk.name, 15f, true, if (on) accent else text)); tc.addView(tv(sk.desc, 11.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) }); r.addView(tc, LinearLayout.LayoutParams(0, -2, 1f))
            if (on) r.addView(tv("使用中", 10.5f, true, accent).apply { setPadding(dp(7), dp(3), dp(7), dp(3)); background = round(soft, 100) })
            r.setOnClickListener {
                haptic(it)
                if (s.skillName == sk.name) { s.skillName = ""; s.skillDesc = ""; toast("已停用技能：${sk.name}") } else { s.skillName = sk.name; s.skillDesc = sk.desc; skills.add(sk.name); getSharedPreferences(PREFS, MODE_PRIVATE).edit().putStringSet("skills", skills).apply(); toast("已选技能：${sk.name}，将随消息加入系统提示词") }
                saveAll(); render(); d?.dismiss()
            }
            rows.addView(r, LinearLayout.LayoutParams(-1, -2)); val ln = View(this); ln.setBackgroundColor(stroke); rows.addView(ln, LinearLayout.LayoutParams(-1, dp(1)))
        }
        val sv = ScrollView(this); sv.addView(rows); col.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f).apply { }); col.layoutParams = LinearLayout.LayoutParams(-1, -2)
        col.addView(tv("技能只作用于当前会话；再次点选可停用。自定义技能由你填写的说明注入，不调用外部服务。", 10.5f, false, muted).apply { setPadding(dp(2), dp(8), dp(2), 0) })
        sv.layoutParams = LinearLayout.LayoutParams(-1, (resources.displayMetrics.heightPixels * 0.52f).toInt())
        d = AlertDialog.Builder(this).setView(col).create(); d.show()
        d.window?.setBackgroundDrawable(round(card, 20, stroke)); d.window?.setLayout((resources.displayMetrics.widthPixels * 0.90f).toInt(), -2)
    }
    private fun pickService() {
        var d: AlertDialog? = null
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.setPadding(dp(18), dp(14), dp(18), dp(12))
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.addView(tv("选择服务", 19f, true, text), LinearLayout.LayoutParams(0, -2, 1f)); head.addView(tv("＋ 添加服务", 12f, true, accent).apply { setPadding(dp(12), dp(7), dp(12), dp(7)); background = round(soft, 100); setOnClickListener { d?.dismiss(); addEndpointDialog() } }); head.addView(tv("×", 20f, true, muted).apply { setPadding(dp(14), dp(2), dp(4), dp(2)); setOnClickListener { d?.dismiss() } }); col.addView(head)
        col.addView(tv("所有服务均为 OpenAI 兼容接口，请求直接由本机发出；本应用不提供云端算力或远程设备。", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) })
        fun svcRow(title: String, sub: String, badge: String, sel: Boolean, onClick: () -> Unit, onLong: (() -> Unit)? = null) {
            val r = LinearLayout(this); r.orientation = LinearLayout.HORIZONTAL; r.gravity = Gravity.CENTER_VERTICAL; r.setPadding(dp(12), dp(12), dp(12), dp(12)); r.background = round(if (sel) soft else card, 18, if (sel) soft else stroke)
            r.addView(icon("grid", 18, if (sel) accent else muted, if (sel) 0 else soft), LinearLayout.LayoutParams(dp(38), dp(38)).apply { rightMargin = dp(8) })
            val tc = LinearLayout(this); tc.orientation = LinearLayout.VERTICAL; val tr = LinearLayout(this); tr.orientation = LinearLayout.HORIZONTAL; tr.gravity = Gravity.CENTER_VERTICAL; tr.addView(tv(title, 14.5f, true, if (sel) accent else text)); if (badge.isNotBlank()) tr.addView(tv(badge, 10.5f, true, accent).apply { setPadding(dp(6), dp(2), dp(6), dp(2)); background = round(card, 100) }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) }); tc.addView(tr); tc.addView(tv(sub, 11f, false, muted).apply { setPadding(0, dp(3), 0, 0) }); r.addView(tc, LinearLayout.LayoutParams(0, -2, 1f))
            if (sel) r.addView(icon("check", 15, accent), LinearLayout.LayoutParams(dp(22), dp(22)))
            r.setOnClickListener { haptic(it); onClick(); d?.dismiss() }; if (onLong != null) r.setOnLongClickListener { onLong(); true }
            col.addView(r, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })
        }
        val defBase = p.getString("base", "https://api.deepseek.com/v1") ?: ""; val defKey = p.getString("key", "") ?: ""
        svcRow("本机默认", "设置页中的 Base URL · $defBase", if (defKey.isNotBlank()) "已配置 Key" else "未配置 Key", activeEndpoint == -1, onClick = { activeEndpoint = -1; saveExtras(); render(); toast("已切换服务：本机默认") })
        endpoints.forEachIndexed { i, e -> svcRow(e.name, e.base + (if (e.key.isNotBlank()) " · Key 已保存" else " · 未填 Key"), if (i == activeEndpoint) "使用中" else "自定义", i == activeEndpoint, onClick = { activeEndpoint = i; saveExtras(); render(); toast("已切换服务：${e.name}") }, onLong = { AlertDialog.Builder(this).setTitle("删除服务").setMessage("确定删除「${e.name}」？").setPositiveButton("删除") { _, _ -> endpoints.removeAt(i); if (activeEndpoint == i) activeEndpoint = -1 else if (activeEndpoint > i) activeEndpoint--; saveExtras(); render(); d?.dismiss(); pickService() }.setNegativeButton("取消", null).show() }) }
        col.addView(tv("长按自定义服务可删除。默认服务使用「设置 → 模型与连接」里的 Base URL 与 API Key。", 10.5f, false, muted).apply { setPadding(dp(2), dp(10), dp(2), 0) })
        d = AlertDialog.Builder(this).setView(col).create(); d.show()
        d.window?.setBackgroundDrawable(round(card, 20, stroke)); d.window?.setLayout((resources.displayMetrics.widthPixels * 0.90f).toInt(), -2)
    }
    private fun addEndpointDialog() {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), dp(2)) }
        val name = edit("服务名称，如：公司网关"); val base = edit("Base URL，如 https://api.example.com/v1"); val key = edit("API Key", "", true); key.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        listOf(name, base, key).forEachIndexed { i, e -> col.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = if (i == 0) 0 else dp(8) }) }
        AlertDialog.Builder(this).setTitle("添加服务").setView(col).setPositiveButton("保存并切换") { _, _ ->
            val n = name.text.toString().trim(); val b = base.text.toString().trim().trimEnd('/')
            if (n.isEmpty() || !b.startsWith("http://") && !b.startsWith("https://")) { toast("请填写名称和以 http(s):// 开头的 Base URL"); return@setPositiveButton }
            if (endpoints.any { it.name == n }) { toast("已有同名服务"); return@setPositiveButton }
            endpoints.add(Endpoint(n.take(24), b, key.text.toString().trim())); activeEndpoint = endpoints.size - 1; saveExtras(); render(); toast("已添加并切换到服务：$n")
        }.setNegativeButton("取消", null).show()
    }
    private fun composerChips(): HorizontalScrollView {
        val sc = HorizontalScrollView(this); sc.isHorizontalScrollBarEnabled = false; val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(0, 0, 0, dp(4))
        fun chip(label: String, iconName: String, onClick: () -> Unit) {
            val c = LinearLayout(this); c.orientation = LinearLayout.HORIZONTAL; c.gravity = Gravity.CENTER_VERTICAL; c.setPadding(dp(8), dp(5), dp(8), dp(5)); c.background = round(card, 100, stroke)
            c.addView(icon(iconName, 12, muted, 0), LinearLayout.LayoutParams(dp(15), dp(15))); c.addView(tv(" $label ▾", 10.5f, true, text).apply { isSingleLine = true; includeFontPadding = false }, LinearLayout.LayoutParams(-2, -2)); c.setOnClickListener { haptic(it); onClick() }
            row.addView(c, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) })
        }
        chip(serviceName(), "grid") { pickService() }
        val sk = cur().skillName; chip(if (sk.isBlank()) "技能" else sk.take(6), "wand") { pickSkill() }
        sc.addView(row); return sc
    }
    private fun showPlusMenu(anchor: View, inp: EditText) {
        val pm = PopupMenu(this, anchor)
        pm.menu.add("添加图片"); pm.menu.add("拍照"); pm.menu.add("语音输入"); pm.menu.add("插入代码块"); pm.menu.add("斜杠命令说明"); pm.menu.add("新建会话"); pm.menu.add("清空当前输入")
        pm.setOnMenuItemClickListener { item -> when (item.title.toString()) {
            "添加图片" -> { attachToComposer = true; pickImage(601) }
            "拍照" -> { attachToComposer = true; launchCamera(true) }
            "语音输入" -> askVoice(inp)
            "插入代码块" -> inp.append("\n```\n\n```\n")
            "斜杠命令说明" -> slashHelp()
            "新建会话" -> {
                if (privateMode) AlertDialog.Builder(this@MainActivity).setTitle("退出私密聊天？").setMessage("新建会话会销毁当前私密对话，聊天内容不会保存。").setPositiveButton("销毁并新建") { _, _ -> newSession(); page = 0; render() }.setNegativeButton("取消", null).show()
                else { newSession(); page = 0; render() }
            }
            "清空当前输入" -> inp.setText("")
        }; true }; pm.show()
    }
    // ---------- 6.7.0 私密聊天 / 项目 / 照片 / 语音 / 朗读 ----------
    private fun enterPrivate() {
        privateMode = true; privateSession = Session("private-" + UUID.randomUUID(), "私密聊天", currentProject, isPrivate = true); currentId = privateSession!!.id
        attachedImage = null; page = 0; chatTab = 0; drawerOpen = false; render()
    }
    private fun exitPrivate() {
        if (!privateMode) return; privateMode = false; privateSession?.msgs?.clear(); privateSession = null
        currentId = sessions.firstOrNull { it.workspace == currentProject }?.id ?: sessions.firstOrNull()?.id ?: ""
        if (currentId.isEmpty()) currentId = newSession(currentProject).id
        page = 0; chatTab = 0; render(); toast("私密对话已销毁")
    }
    private fun markShared(s: Session) { if (!s.isPrivate) { sharedIds.add(s.id); saveShared() } }
    private fun ensureTts() {
        if (tts != null) return
        tts = TextToSpeech(this) { st ->
            ttsReady = st == TextToSpeech.SUCCESS
            if (ttsReady) {
                runCatching { tts?.language = Locale.CHINA }
                runCatching { tts?.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                    override fun onStart(utteranceId: String?) {}
                    override fun onDone(utteranceId: String?) { handler.post { if (!isFinishing) { speakingKey = ""; render() } } }
                    @Deprecated("Deprecated in Java") override fun onError(utteranceId: String?) { handler.post { if (!isFinishing) { speakingKey = ""; render() } } }
                }) }
                handler.post { val q = pendingSpeech; pendingSpeech = null; if (q != null) speak(q.first, q.second) }
            }
        }
    }
    private fun speak(text: String, key: String = "") {
        if (text.isBlank()) return
        ensureTts()
        if (!ttsReady) { pendingSpeech = text to key; speakingKey = key; toast("语音引擎初始化中…"); return }
        speakingKey = key
        runCatching { tts?.setSpeechRate(ttsRate); tts?.speak(text.take(2800), TextToSpeech.QUEUE_FLUSH, null, "dsh_" + System.currentTimeMillis()) }.onFailure { speakingKey = ""; toast("朗读失败：${it.message}") }
    }
    private fun toggleSpeak(key: String, text: String) {
        if (speakingKey == key) { speakingKey = ""; pendingSpeech = null; runCatching { tts?.stop() }; render(); return }
        speak(text, key); render()
    }
    private fun askVoice(inp: EditText) {
        if (Build.VERSION.SDK_INT >= 23 && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            pendingVoiceInput = inp; requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 501); return
        }
        showVoiceDialog(inp)
    }
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 501) {
            val ok = grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED
            val target = pendingVoiceInput; pendingVoiceInput = null
            if (ok && target != null) showVoiceDialog(target) else toast("需要麦克风权限才能使用语音输入")
        }
    }
    private fun showVoiceDialog(inp: EditText) {
        if (!SpeechRecognizer.isRecognitionAvailable(this)) { toast("当前设备没有可用的语音识别服务"); return }
        val col = LinearLayout(this); col.orientation = LinearLayout.VERTICAL; col.gravity = Gravity.CENTER_HORIZONTAL; col.setPadding(dp(20), dp(22), dp(20), dp(16))
        col.addView(icon("mic", 26, Color.WHITE, accent), LinearLayout.LayoutParams(dp(56), dp(56)))
        col.addView(tv("语音输入", 16.5f, true, text).apply { setPadding(0, dp(10), 0, 0) })
        voiceStatus = tv("正在聆听，请说话…", 12.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(7), 0, dp(8)) }; col.addView(voiceStatus)
        voiceText = tv("识别结果会显示在这里", 14f, false, text).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(10), dp(10), dp(10)); background = round(card, 16, stroke); minHeight = dp(76) }; col.addView(voiceText, LinearLayout.LayoutParams(-1, -2))
        val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.setPadding(0, dp(12), 0, 0)
        voiceStopBtn = tv("说完了 · 停止", 14f, true, Color.WHITE).apply { gravity = Gravity.CENTER; setPadding(dp(14), dp(11), dp(14), dp(11)); background = round(accent, 16) }
        row.addView(voiceStopBtn, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(btn("取消", false) { voiceDialog?.dismiss() }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) }); col.addView(row, LinearLayout.LayoutParams(-1, -2))
        col.addView(tv("由系统语音识别服务转写，音频不会保存到应用。", 10.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) })
        val d = AlertDialog.Builder(this).setView(col).create(); voiceDialog = d
        val rec = SpeechRecognizer.createSpeechRecognizer(this); recognizer = rec
        val finalText = StringBuilder()
        var listening = true
        rec.setRecognitionListener(object : android.speech.RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) { voiceStatus?.text = "请开始说话…" }
            override fun onBeginningOfSpeech() { voiceStatus?.text = "正在聆听…" }
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() { voiceStatus?.text = "正在整理文字…" }
            override fun onError(error: Int) { listening = false; voiceStatus?.text = if (error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT) "没有听清，可点「重新说」再试一次" else "识别失败（错误 $error），可重试或取消"; voiceStopBtn?.text = "重新说" }
            override fun onResults(results: Bundle?) {
                val list = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION) ?: ArrayList()
                val txt = list.joinToString("").trim(); if (txt.isNotEmpty()) { inp.setText(txt); inp.setSelection(txt.length); toast("已填入语音识别结果") }
                d.dismiss()
            }
            override fun onPartialResults(partialResults: Bundle?) {
                val list = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION) ?: return
                val txt = list.joinToString("").trim(); if (txt.isNotEmpty()) { voiceText?.text = txt; finalText.setLength(0); finalText.append(txt) }
            }
            override fun onEvent(eventType: Int, params: Bundle?) {}
        })
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, "zh-CN"); putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true); putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 3)
        }
        fun start() { runCatching { rec.startListening(intent) }.onFailure { listening = false; voiceStatus?.text = "无法启动语音识别：${it.message}"; voiceStopBtn?.text = "重新说" } }
        voiceStopBtn?.setOnClickListener {
            if (listening) { listening = false; runCatching { rec.stopListening() }; voiceStopBtn?.text = "正在识别…"; voiceStatus?.text = "正在整理文字…" }
            else { listening = true; voiceText?.text = "识别结果会显示在这里"; voiceStopBtn?.text = "说完了 · 停止"; start() }
        }
        d.setOnDismissListener { runCatching { rec.destroy() }; if (recognizer === rec) recognizer = null; voiceDialog = null }
        d.show(); d.window?.setBackgroundDrawable(round(card, 20, stroke)); d.window?.setLayout((resources.displayMetrics.widthPixels * 0.9f).toInt(), -2)
        start()
    }
    private fun pickImage(req: Int) {
        val i = Intent(Intent.ACTION_GET_CONTENT).apply { type = "image/*"; addCategory(Intent.CATEGORY_OPENABLE) }
        runCatching { startActivityForResult(Intent.createChooser(i, "选择图片"), req) }.onFailure { toast("未找到图片选择器") }
    }
    private fun launchCamera(attach: Boolean) {
        attachToComposer = attach; cameraUri = null
        runCatching {
            var output: Uri? = null
            if (Build.VERSION.SDK_INT >= 29) {
                val values = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, "dsh_camera_${System.currentTimeMillis()}.jpg")
                    put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                    put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/DeepSeekHarness")
                }
                output = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                cameraUri = output
            }
            val i = Intent(MediaStore.ACTION_IMAGE_CAPTURE)
            if (output != null) i.putExtra(MediaStore.EXTRA_OUTPUT, output)
            startActivityForResult(i, 603)
        }.onFailure { attachToComposer = false; cameraUri = null; toast("未找到相机应用") }
    }
    private fun importImage(uri: Uri): String? {
        return runCatching {
            val o = BitmapFactory.Options(); o.inJustDecodeBounds = true; contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, o) }
            var sample = 1; while (o.outWidth / sample > 1600 || o.outHeight / sample > 1600) sample *= 2
            val o2 = BitmapFactory.Options().apply { inSampleSize = sample }
            var bmp = contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, o2) } ?: return null
            val ori = runCatching { contentResolver.openInputStream(uri)?.use { android.media.ExifInterface(it).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, android.media.ExifInterface.ORIENTATION_NORMAL) } ?: 1 }.getOrDefault(1)
            val deg = when (ori) { 6 -> 90f; 3 -> 180f; 8 -> 270f; else -> 0f }
            if (deg != 0f) { val m = Matrix(); m.postRotate(deg); bmp = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true) }
            val dir = File(filesDir, "photos").apply { mkdirs() }
            val f = File(dir, "photo_${System.currentTimeMillis()}.jpg"); FileOutputStream(f).use { bmp.compress(Bitmap.CompressFormat.JPEG, 86, it) }
            f.absolutePath
        }.getOrNull()
    }
    private fun openMemoryFile() {
        val i = Intent(Intent.ACTION_GET_CONTENT).apply { type = "text/*"; addCategory(Intent.CATEGORY_OPENABLE) }
        runCatching { startActivityForResult(Intent.createChooser(i, "选择记忆文本文件"), 602) }.onFailure { toast("未找到文件选择器") }
    }
    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != RESULT_OK) { if (requestCode == 601 || requestCode == 603) attachToComposer = false; if (requestCode == 603) { cameraUri?.let { runCatching { contentResolver.delete(it, null, null) } }; cameraUri = null }; return }
        if (requestCode == 603) {
            val uri = cameraUri; cameraUri = null
            if (uri != null) {
                val path = importImage(uri)
                runCatching { contentResolver.delete(uri, null, null) }
                if (path == null) { attachToComposer = false; toast("照片保存失败"); return }
                if (attachToComposer) { attachedImage = path; attachToComposer = false; page = 0; render(); toast("照片已附加到下一条消息") } else { page = 0; render(); toast("照片已附加到下一条消息") }
                return
            }
            val bmp = data?.extras?.get("data") as? Bitmap
            if (bmp == null) { attachToComposer = false; toast("没有获取到拍摄的照片"); return }
            val path = runCatching { val dir = File(filesDir, "photos").apply { mkdirs() }; val f = File(dir, "camera_${System.currentTimeMillis()}.jpg"); FileOutputStream(f).use { bmp.compress(Bitmap.CompressFormat.JPEG, 88, it) }; f.absolutePath }.getOrNull()
            if (path == null) { attachToComposer = false; toast("照片保存失败"); return }
            if (attachToComposer) { attachedImage = path; attachToComposer = false; page = 0; render(); toast("照片已附加到下一条消息") } else { page = 0; render(); toast("照片已附加到下一条消息") }
            return
        }
        if (requestCode == 601) {
            val uri = data?.data ?: return; val path = importImage(uri)
            if (path == null) { toast("图片读取失败"); attachToComposer = false; return }
            if (attachToComposer) { attachedImage = path; attachToComposer = false; page = 0; render(); toast("图片已附加到下一条消息") }
            else { if (page == 8) render(); toast("已保存到照片库") }
        } else if (requestCode == 602) {
            val uri = data?.data ?: return
            val txt = runCatching { contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() } }.getOrNull().orEmpty()
            val lines = txt.split('\n').map { it.trim().trimStart('-', '*', '•').trim() }.filter { it.isNotEmpty() }
            var added = 0; lines.forEach { if (!memories.contains(it)) { memories.add(it); added++ } }
            saveAll(); render(); toast(if (added > 0) "已从文件导入 $added 条记忆" else "文件中没有新的记忆条目")
        }
    }
    private fun renderPhotos(body: LinearLayout) {
        val head = LinearLayout(this); head.orientation = LinearLayout.HORIZONTAL; head.gravity = Gravity.CENTER_VERTICAL; head.setPadding(dp(2), dp(10), dp(2), dp(8))
        val hc = LinearLayout(this); hc.orientation = LinearLayout.VERTICAL; hc.addView(tv("图片与拍照", 21f, true, text)); hc.addView(tv("保存在应用私有目录，可附加到对话发给支持视觉的模型", 12f, false, muted).apply { setPadding(0, dp(5), 0, 0) }); head.addView(hc, LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(btn("＋ 添加图片", true) { attachToComposer = false; pickImage(601) }); body.addView(head)
        val camRow = LinearLayout(this); camRow.orientation = LinearLayout.HORIZONTAL; camRow.gravity = Gravity.END; camRow.setPadding(0, 0, 0, dp(4))
        camRow.addView(btn("拍照（系统相机 · 原图）", false) { launchCamera(false) }); body.addView(camRow)
        val dir = File(filesDir, "photos"); val files = dir.listFiles()?.filter { it.isFile && it.name.endsWith(".jpg") }?.sortedByDescending { it.lastModified() } ?: emptyList()
        if (files.isEmpty()) { val e = cardView(24); e.addView(tv("还没有图片", 15f, true, text).apply { gravity = Gravity.CENTER }); e.addView(tv("点右上角添加图片，或在对话输入框的 ＋ 里选择「添加图片」。", 12.5f, false, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) }); body.addView(e, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }); return }
        files.forEach { f ->
            val c = cardView(12)
            c.addView(thumbView(f.absolutePath, 220), LinearLayout.LayoutParams(-1, dp(190)))
            val row = LinearLayout(this); row.orientation = LinearLayout.HORIZONTAL; row.gravity = Gravity.CENTER_VERTICAL; row.setPadding(0, dp(10), 0, 0)
            val meta = LinearLayout(this); meta.orientation = LinearLayout.VERTICAL; meta.addView(tv(f.name, 12.5f, true, text)); meta.addView(tv("${dfmt("yyyy-MM-dd HH:mm", f.lastModified())} · ${f.length() / 1024} KB", 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0) }); row.addView(meta, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(btn("用于对话", false) { attachedImage = f.absolutePath; page = 0; chatTab = 0; render(); toast("图片已附加，可继续输入文字") }, LinearLayout.LayoutParams(-2, -2).apply { rightMargin = dp(6) })
            row.addView(btn("删除", false) { AlertDialog.Builder(this@MainActivity).setTitle("删除图片").setMessage("确定从本机照片库删除 ${f.name}？已发送消息里的图片记录可能失效。").setPositiveButton("删除") { _, _ -> f.delete(); render() }.setNegativeButton("取消", null).show() }, LinearLayout.LayoutParams(-2, -2))
            c.addView(row); body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }
    private fun showProjectPicker() {
        val items = (projects + listOf("＋ 新建项目…", "管理项目…")).toTypedArray()
        AlertDialog.Builder(this).setTitle("选择项目").setItems(items) { _, i ->
            if (i < projects.size) { currentProject = projects[i]; saveProjects(); render() }
            else if (i == projects.size) newProjectDialog() else manageProjects()
        }.setNegativeButton("取消", null).show()
    }
    private fun newProjectDialog() {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), dp(2)) }
        val name = edit("项目名称，如：手机端重构"); col.addView(name, LinearLayout.LayoutParams(-1, -2))
        AlertDialog.Builder(this).setTitle("新建项目").setView(col).setPositiveButton("创建") { _, _ ->
            val n = name.text.toString().trim(); if (n.isEmpty()) { toast("项目名称不能为空") } else if (projects.contains(n)) { toast("已有同名项目") } else { projects.add(n); currentProject = n; saveProjects(); render(); toast("已创建并切换到项目：$n") }
        }.setNegativeButton("取消", null).show()
    }
    private fun manageProjects() {
        val items = projects.toTypedArray()
        AlertDialog.Builder(this).setTitle("管理项目").setItems(items) { _, i -> manageOneProject(projects[i]) }.setPositiveButton("新建项目") { _, _ -> newProjectDialog() }.setNegativeButton("关闭", null).show()
    }
    private fun manageOneProject(name: String) {
        val acts = arrayOf("重命名", "删除项目（会话移至默认项目）")
        AlertDialog.Builder(this).setTitle(name).setItems(acts) { _, i ->
            if (i == 0) {
                val e = edit("项目名称", name); val wrap = LinearLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(e, LinearLayout.LayoutParams(-1, -2)) }
                AlertDialog.Builder(this).setTitle("重命名项目").setView(wrap).setPositiveButton("保存") { _, _ ->
                    val n = e.text.toString().trim(); if (n.isNotEmpty() && !projects.contains(n)) { projects[projects.indexOf(name)] = n; sessions.forEach { if (it.workspace == name) it.workspace = n }; if (currentProject == name) currentProject = n; saveProjects(); saveAll(); render() }
                }.setNegativeButton("取消", null).show()
            } else {
                if (name == "默认项目") { toast("默认项目不可删除"); return@setItems }
                projects.remove(name); sessions.forEach { if (it.workspace == name) it.workspace = "默认项目" }
                if (currentProject == name) currentProject = "默认项目"; saveProjects(); saveAll(); render(); toast("已删除项目，会话已移至默认项目")
            }
        }.setNegativeButton("返回") { _, _ -> manageProjects() }.show()
    }
    private fun showCreatePlugin() {
        AlertDialog.Builder(this@MainActivity).setTitle("创建你的插件").setMessage("插件开发使用官方 plugin-creator 技能：\n\n1. 在桌面端工作区运行 dsh plugin create\n2. 编写 plugin.json 与入口逻辑\n3. dsh plugin --profile web add ./your-plugin\n4. 通过 cordis.run 发布并在「插件」页搜索安装\n\nAndroid 端可在「插件」页搜索、复制安装命令。").setPositiveButton("去插件市场") { _, _ -> page = 1; render() }.setNegativeButton("关闭", null).show()
    }
    private fun feedback() { runCatching { startActivity(Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:support@deepseek.com?subject=DeepSeek%20Harness%20Android%20$VERSION"))); }.onFailure { toast("未找到邮件应用") } }
    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()
    private fun copyText(s: String) { val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager; cm.setPrimaryClip(ClipData.newPlainText("dsh", s)); toast("已复制") }
    private fun shareText(s: String) { markShared(cur()); val i = Intent(Intent.ACTION_SEND).apply { type = "text/plain"; putExtra(Intent.EXTRA_SUBJECT, cur().title); putExtra(Intent.EXTRA_TEXT, s) }; runCatching { startActivity(Intent.createChooser(i, "分享会话")) } }
    private fun sessionMarkdown(s: Session): String { val sb = StringBuilder("# ${s.title}\n\n- Session ID: `${s.id}`${if (s.agentName.isNotBlank()) "\n- 智能体：${s.agentName}" else ""}\n- 模型：${effectiveModel("")}\n- 导出时间：${java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss", java.util.Locale.US).format(java.util.Date())}\n\n---\n\n"); s.msgs.forEach { m -> if (m.role == "user") sb.append("## 用户\n\n${m.content}\n\n") else { sb.append("## DeepSeek Harness\n\n"); if (m.reasoning.isNotBlank()) sb.append("<details><summary>分析过程</summary>\n\n${m.reasoning}\n\n</details>\n\n"); if (m.content.isNotBlank()) sb.append(m.content).append("\n\n"); if (m.errorCode.isNotEmpty()) sb.append("> 本轮运行失败：${m.errorMsg}\n\n") } }; return sb.toString() }
    private fun exportAll(): String { val sb = StringBuilder("# DeepSeek Harness 全部会话\n\n共 ${sessions.size} 个会话\n\n"); sessions.sortedByDescending { it.updated }.forEach { sb.append(sessionMarkdown(it)).append("\n\n---\n\n") }; copyText(sb.toString()); toast("已生成并复制全部会话 Markdown"); return sb.toString() }
    private fun exportCurrent() { exportCurrentLog(false) }
    private fun downloadLog() {
        val md = sessionMarkdown(cur()); runCatching { val name = "${cur().title.replace(Regex("[\\\\/:*?\"<>|]"), "_")}_${System.currentTimeMillis()}.md"; val values = android.content.ContentValues().apply { put(MediaStore.Downloads.DISPLAY_NAME, name); put(MediaStore.Downloads.MIME_TYPE, "text/markdown"); put(MediaStore.Downloads.RELATIVE_PATH, "Download/DeepSeekHarness") }; val uri = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)!!; contentResolver.openOutputStream(uri)!!.use { it.write(md.toByteArray()) }; toast("已保存到 下载/DeepSeekHarness/$name") }.onFailure { runCatching { val f = File(getExternalFilesDir(null), "sessions"); f.mkdirs(); val file = File(f, "${cur().title}_log.md"); file.writeText(md); toast("已保存：${file.absolutePath}") }.onFailure { toast("保存失败：${it.message}") } }
    }
    private fun exportCurrentLog(share: Boolean) { val md = sessionMarkdown(cur()); copyText(md); downloadLog(); if (share) shareText(md) }

    // ---------- chat / API ----------
    private fun apiContent(m: Msg): Any {
        if (m.image.isBlank()) return m.content
        val f = File(m.image); if (!f.exists()) return m.content
        val b64 = runCatching { Base64.encodeToString(f.readBytes(), Base64.NO_WRAP) }.getOrNull() ?: return m.content
        val arr = JSONArray(); if (m.content.isNotBlank()) arr.put(JSONObject().put("type", "text").put("text", m.content))
        arr.put(JSONObject().put("type", "image_url").put("image_url", JSONObject().put("url", "data:image/jpeg;base64,$b64"))); return arr
    }
    private fun enabledNativePlugins(): List<NativePlugin> = NATIVE_PLUGINS.filter { pluginCfg.contains(it.id) }
    // ---------- DeepSeek 账号登录（对照官方 packages/account/deepseek-account：PKCE + 本机回环回调） ----------
    private fun accountHeaders(token: String? = null, json: Boolean = false): MutableMap<String, String> {
        val h = mutableMapOf(
            "x-client-platform" to "web",
            "x-client-version" to DSH_CLIENT_VERSION,
            "x-client-locale" to "zh_CN",
            "x-client-bundle-id" to "",
            "x-client-timezone-offset" to (java.util.TimeZone.getDefault().rawOffset / 1000).toString(),
            "User-Agent" to "DeepSeek-Harness-Android/$VERSION"
        )
        if (json) h["content-type"] = "application/json"
        if (!token.isNullOrBlank()) h["x-dsh-auth-token"] = token
        return h
    }
    private fun accountHttp(urlStr: String, method: String, body: String?, headers: Map<String, String>): Pair<Int, String> {
        val c = URL(urlStr).openConnection() as HttpURLConnection
        c.requestMethod = method; c.connectTimeout = 20000; c.readTimeout = 30000
        c.instanceFollowRedirects = false
        headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
        if (body != null) { c.doOutput = true; c.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) } }
        val code = c.responseCode
        val stream = if (code in 200..299) c.inputStream else c.errorStream
        val txt = runCatching { stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: "" }.getOrDefault("")
        c.disconnect()
        return code to txt
    }
    private fun accountBizData(text: String): JSONObject {
        val o = JSONObject(text)
        if (o.optInt("code", -1) != 0) throw IllegalStateException("平台返回错误码 ${o.optInt("code", -1)}")
        val data = o.optJSONObject("data") ?: throw IllegalStateException("平台响应缺少 data")
        val biz = data.optInt("biz_code", -1)
        if (biz != 0) throw IllegalStateException("授权服务返回错误码 $biz")
        return data.optJSONObject("biz_data") ?: throw IllegalStateException("平台响应缺少 biz_data")
    }
    private fun b64Url(b: ByteArray): String = Base64.encodeToString(b, Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)
    private fun randomB64Url(): String { val b = ByteArray(32); SecureRandom().nextBytes(b); return b64Url(b) }
    private fun extractAccountName(o: JSONObject?): String {
        if (o == null) return ""
        val ip = o.optJSONObject("id_profile")
        return listOf(o.optString("mobile_number"), o.optString("mobile"), o.optString("email"), ip?.optString("name"), ip?.optString("nickname"), o.optString("name"), o.optString("nickname"), o.optString("display_name"), o.optString("username"))
            .firstOrNull { !it.isNullOrBlank() && it != "null" }?.trim().orEmpty()
    }
    private fun refreshAccountModels() {
        val tok = accountToken(); if (tok.isEmpty()) return
        runCatching {
            val (code, txt) = accountHttp("$ACCOUNT_INFERENCE/models", "GET", null, accountHeaders(tok))
            if (code !in 200..299) return@runCatching
            val arr = JSONObject(txt).optJSONArray("data") ?: return@runCatching
            val list = ArrayList<Pair<String, String>>()
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                val id = o.optString("id", "").trim(); if (id.isEmpty()) continue
                val label = o.optString("display_name", "").ifBlank { o.optString("name", "") }.ifBlank { id }
                list.add(id to modelNameOf(id, label))
            }
            if (list.isNotEmpty()) {
                accountModels.clear(); accountModels.addAll(list)
                val ja = JSONArray(); list.forEach { ja.put(JSONObject().put("id", it.first).put("name", it.second)) }
                getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("account_models", ja.toString()).apply()
                runOnUiThread { if (page == 7) render() }
            }
        }
    }
    private fun cancelAccountLogin() {
        accountLoginCancelled = true
        runCatching { accountLoginSocket?.close() }
        accountLoginSocket = null
        runCatching { accountLoginWebView?.stopLoading(); accountLoginWebView?.destroy() }; accountLoginWebView = null
    }
    private fun startAccountLogin() {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        accountLoginCancelled = false
        val root = LinearLayout(this); root.orientation = LinearLayout.VERTICAL; root.setBackgroundColor(Color.WHITE)
        root.setPadding(dp(22), dp(20), dp(22), dp(10))
        val titleTv = tv("登录 DeepSeek 账号", 20f, true, Color.parseColor("#1B1B1F")); titleTv.setPadding(dp(4), 0, 0, dp(8))
        root.addView(titleTv, LinearLayout.LayoutParams(-1, -2))
        val container = FrameLayout(this)
        val loading = LinearLayout(this); loading.orientation = LinearLayout.VERTICAL; loading.gravity = Gravity.CENTER
        val loadingPb = ProgressBar(this); loading.addView(loadingPb, LinearLayout.LayoutParams(dp(34), dp(34)))
        val loadingTv = tv("正在加载 DeepSeek 官方授权页…", 12.5f, false, muted); loadingTv.gravity = Gravity.CENTER; loadingTv.setPadding(0, dp(12), 0, 0)
        loading.addView(loadingTv); container.addView(loading, FrameLayout.LayoutParams(-1, -1))
        root.addView(container, LinearLayout.LayoutParams(-1, 0, 1f))
        val cancelRow = LinearLayout(this); cancelRow.gravity = Gravity.END or Gravity.CENTER_VERTICAL
        val cancelTv = tv("取消", 16f, true, Color.parseColor("#00897B")); cancelTv.setPadding(dp(18), dp(12), dp(10), dp(12))
        cancelTv.setOnClickListener { cancelAccountLogin(); accountLoginDialog?.dismiss() }
        cancelRow.addView(cancelTv); root.addView(cancelRow, LinearLayout.LayoutParams(-1, -2))
        val dlg = android.app.Dialog(this)
        dlg.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        dlg.setContentView(root, android.view.ViewGroup.LayoutParams(-1, -1))
        dlg.setCanceledOnTouchOutside(false)
        dlg.setOnCancelListener { cancelAccountLogin() }
        dlg.show(); accountLoginDialog = dlg
        dlg.window?.let { w ->
            val dm = resources.displayMetrics
            w.setLayout((dm.widthPixels * 0.96f).toInt(), (dm.heightPixels * 0.84f).toInt())
            w.setBackgroundDrawable(android.graphics.drawable.GradientDrawable().apply { setColor(Color.WHITE); cornerRadius = dp(26).toFloat() })
        }
        thread {
            var ss: ServerSocket? = null
            try {
                val verifier = randomB64Url(); val state = randomB64Url()
                val challenge = b64Url(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.UTF_8)))
                ss = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")); accountLoginSocket = ss
                val redirectUri = "http://127.0.0.1:${ss.localPort}/oauth/callback"
                val initBody = JSONObject().put("code_challenge", challenge).put("code_challenge_method", "S256").put("state", state)
                    .put("redirect_uri", redirectUri).put("locale", "zh_CN").put("login_source", "web").toString()
                val (ic, itxt) = accountHttp("$ACCOUNT_PLATFORM/auth-api/v0/dsh/auth_init", "POST", initBody, accountHeaders(null, true))
                if (ic !in 200..299) throw IllegalStateException("申请授权失败（HTTP $ic）")
                val biz = accountBizData(itxt)
                val authorizeUrl = biz.optString("authorize_url", "")
                val expiresIn = biz.optInt("expires_in", 300).coerceIn(30, 900)
                if (authorizeUrl.isEmpty()) throw IllegalStateException("平台未返回授权地址")
                handler.post {
                    if (accountLoginCancelled) return@post
                    runCatching {
                        loadingTv.text = "正在加载 DeepSeek 官方授权页…"
                        val wv = WebView(this@MainActivity)
                        wv.settings.javaScriptEnabled = true
                        wv.settings.domStorageEnabled = true
                        wv.settings.useWideViewPort = true
                        wv.settings.loadWithOverviewMode = true
                        CookieManager.getInstance().setAcceptCookie(true)
                        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)
                        wv.webChromeClient = WebChromeClient()
                        fun checkLoginContent(view: WebView, url: String?, attempt: Int) {
                            view.evaluateJavascript("(function(){var r=document.getElementById('root');return JSON.stringify({title:document.title,href:location.href,root:r?r.innerHTML.length:-1,txt:(document.body?document.body.innerText:'').slice(0,120)});})()") { v ->
                                val o = runCatching { JSONObject(if (v == "null") "{}" else v.trim('"').replace("\\\"", "\"")) }.getOrNull()
                                val rootLen = o?.optInt("root", -1) ?: -1
                                if (rootLen > 20) { loadingPb.visibility = View.GONE; loadingTv.visibility = View.GONE }
                                else if (rootLen == 0 && attempt >= 2) {
                                    loadingPb.visibility = View.GONE; loadingTv.visibility = View.VISIBLE
                                    loadingTv.text = "授权页没有返回可显示内容\n请检查网络后取消重试"
                                } else if (attempt < 4) handler.postDelayed({ if (!accountLoginCancelled && accountLoginDialog?.isShowing == true) checkLoginContent(view, url, attempt + 1) }, 2500)
                            }
                        }
                        wv.webViewClient = object : WebViewClient() {
                            override fun onPageFinished(view: WebView?, url: String?) {
                                super.onPageFinished(view, url)
                                loadingTv.text = "正在加载 DeepSeek 官方授权页…"
                                handler.postDelayed({ if (!accountLoginCancelled && accountLoginDialog?.isShowing == true) checkLoginContent(view!!, url, 0) }, 600)
                            }
                            override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
                                super.onReceivedError(view, request, error)
                                if (request?.isForMainFrame == true) { loadingPb.visibility = View.GONE; loadingTv.visibility = View.VISIBLE; loadingTv.text = "授权页加载失败：${error?.description ?: "网络不可用"}\n请检查网络后取消重试" }
                            }
                        }
                        accountLoginWebView = wv
                        container.addView(wv, FrameLayout.LayoutParams(-1, -1))
                        loading.bringToFront()
                        wv.loadUrl(authorizeUrl)
                    }.onFailure {
                        cancelAccountLogin(); toast("无法打开内置登录页：${it.message}"); accountLoginDialog?.dismiss()
                    }
                }
                ss.soTimeout = 15000
                val deadline = System.currentTimeMillis() + expiresIn * 1000L
                var authCode = ""; var lastErr = ""
                while (!accountLoginCancelled && System.currentTimeMillis() < deadline && authCode.isEmpty()) {
                    val client = runCatching { ss.accept() }.getOrNull() ?: continue
                    runCatching {
                        client.soTimeout = 8000
                        val reader = client.inputStream.bufferedReader(Charsets.ISO_8859_1)
                        val requestLine = reader.readLine().orEmpty()
                        val target = requestLine.split(" ").getOrNull(1) ?: "/"
                        val uri = Uri.parse("http://127.0.0.1$target")
                        var status = "400 Bad Request"; var body = "<html><head><meta charset=\"utf-8\"><title>DeepSeek 登录</title></head><body style=\"font-family:sans-serif;text-align:center;padding:48px 20px\"><h2>授权回调无效</h2><p>请回到 DeepSeek Harness 重新发起登录。</p></body></html>"
                        if (uri.path == "/oauth/callback") {
                            val c = uri.getQueryParameter("code").orEmpty(); val st = uri.getQueryParameter("state").orEmpty()
                            if (st == state && c.isNotEmpty()) {
                                authCode = c; status = "200 OK"
                                body = "<html><head><meta charset=\"utf-8\"><title>DeepSeek 登录成功</title></head><body style=\"font-family:sans-serif;text-align:center;padding:48px 20px\"><h2>授权完成</h2><p>已收到 DeepSeek 账号授权，现在可以关闭此页面并返回 DeepSeek Harness。</p></body></html>"
                            } else { lastErr = "回调校验失败，请重新登录" }
                        }
                        val bytes = body.toByteArray(Charsets.UTF_8)
                        val header = "HTTP/1.1 $status\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n"
                        runCatching { client.getOutputStream().use { it.write(header.toByteArray(Charsets.ISO_8859_1)); it.write(bytes); it.flush() } }
                        client.close()
                    }
                }
                if (authCode.isEmpty()) throw IllegalStateException(if (lastErr.isNotEmpty()) lastErr else if (accountLoginCancelled) "已取消登录" else "等待浏览器授权超时，请重试")
                val devId = p.getString("account_device_id", "").orEmpty().ifBlank { UUID.randomUUID().toString().also { p.edit().putString("account_device_id", it).apply() } }
                val abi = Build.SUPPORTED_ABIS?.firstOrNull() ?: "arm64-v8a"
                val exBody = JSONObject().put("code", authCode).put("code_verifier", verifier).put("redirect_uri", redirectUri)
                    .put("device_id", devId).put("device_model", "android-$abi").put("os_version", "Android ${Build.VERSION.RELEASE}").toString()
                val (ec, etxt) = accountHttp("$ACCOUNT_PLATFORM/auth-api/v0/dsh/auth_exchange", "POST", exBody, accountHeaders(null, true))
                if (ec !in 200..299) throw IllegalStateException("授权兑换失败（HTTP $ec）")
                val ex = accountBizData(etxt)
                val token = ex.optString("token", ""); if (token.isEmpty()) throw IllegalStateException("平台未返回账号令牌")
                var name = extractAccountName(ex.optJSONObject("user"))
                if (name.isEmpty()) runCatching {
                    val (pc, ptxt) = accountHttp("$ACCOUNT_PLATFORM/auth-api/v0/users/current", "GET", null, accountHeaders(token))
                    if (pc in 200..299) name = extractAccountName(JSONObject(ptxt).optJSONObject("data")?.optJSONObject("biz_data"))
                }
                if (name.isEmpty()) name = "DeepSeek 用户"
                p.edit().putString("account_token", token).putString("account_name", name).putString("account_contact", name).putBoolean("use_account", true).apply(); DshRuntime.writeAccountCredential(this, token)
                refreshAccountModels(); refreshAccountDetails()
                handler.post {
                    runCatching { accountLoginWebView?.destroy() }; accountLoginWebView = null
                    runCatching { accountLoginDialog?.dismiss() }; accountLoginDialog = null
                    Toast.makeText(applicationContext, "已登录 DeepSeek 账号：$name", Toast.LENGTH_LONG).show()
                    if (!isFinishing && !isDestroyed) { if (page == 0) page = 7; render() }
                }
            } catch (e: Throwable) {
                handler.post {
                    runCatching { accountLoginWebView?.destroy() }; accountLoginWebView = null
                    runCatching { accountLoginDialog?.dismiss() }; accountLoginDialog = null
                    if (!accountLoginCancelled && !isFinishing && !isDestroyed) infoDialog("登录失败", "DeepSeek 账号登录未完成：\n\n${e.message ?: e.javaClass.simpleName}\n\n请检查网络后重试；也可以继续使用 API Key 接入其他模型。")
                }
            } finally { runCatching { ss?.close() }; accountLoginSocket = null }
        }
    }
    private fun accountManageDialog() {
        val signed = accountToken().isNotEmpty()
        if (!signed) { startAccountLogin(); return }
        val bal = if (accountBalance().isNotBlank()) "\n账户余额：${accountBalance()}" else ""
        AlertDialog.Builder(this).setTitle("DeepSeek 账号")
            .setMessage("已登录：${displayAccountName(accountContact())}$bal\n\n账号令牌只保存在本机私有存储，并写入官方 DSH 凭证存储。")
            .setPositiveButton("重新登录") { _, _ -> startAccountLogin() }
            .setNeutralButton("退出账号") { _, _ -> AlertDialog.Builder(this@MainActivity).setTitle("退出 DeepSeek 账号").setMessage("将删除本机保存的 DeepSeek 账号令牌并通知官方退出登录；会话、记忆、图片和 API Key 不会被删除。").setPositiveButton("退出账号") { _, _ -> signOutAccount(); toast("已退出 DeepSeek 账号"); render() }.setNegativeButton("取消", null).show() }
            .setNegativeButton("关闭", null).show()
    }
    private fun pickEffort() {
        val names = listOf("Low", "High", "Max")
        AlertDialog.Builder(this).setTitle("推理等级").setSingleChoiceItems(names.toTypedArray(), effortKeys.indexOf(reasoningEffort).coerceAtLeast(0)) { d, i -> reasoningEffort = effortKeys[i]; getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("reasoning_effort", reasoningEffort).apply(); d.dismiss(); render(); toast("推理等级：${effortLabel()}") }.setNegativeButton("取消", null).show()
    }
    private fun signOutAccount() {
        val tok = accountToken(); val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        p.edit().remove("account_token").remove("account_name").remove("account_contact").remove("account_balance").remove("account_models").apply()
        DshRuntime.clearAccountCredential(this)
        accountModels.clear()
        if (tok.isNotEmpty()) thread { runCatching { accountHttp("$ACCOUNT_PLATFORM/auth-api/v0/users/logout", "POST", null, accountHeaders(tok)) } }
    }

    private fun buildSystemParts(s: Session): List<String> {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val sysParts = ArrayList<String>()
        if (s.agentPrompt.isNotBlank()) sysParts.add("【智能体：${s.agentName.ifBlank { "自定义" }}】\n${s.agentPrompt}")
        if (memoryEnabled && memories.isNotEmpty() && !s.isPrivate) sysParts.add("【长期记忆】\n" + memories.joinToString("\n") { "- $it" })
        
        sysParts.add("【推理等级】" + mapOf("low" to "Low：快速简洁作答", "high" to "High：先充分推理再作答（默认）", "max" to "Max：使用最大推理深度")[reasoningEffort]!!)
        val enabledNames = enabledNativePlugins().joinToString("、") { it.name }
        if (enabledNames.isNotBlank() && !s.isPrivate) sysParts.add("【已启用本机插件】$enabledNames。需要实时信息或读取网址时请调用对应工具，不要编造结果；不需要时不要调用。")
        val sys = p.getString("sys", "")?.trim().orEmpty()
        if (sys.isNotEmpty()) sysParts.add(sys)
        return sysParts
    }
    private fun contextHistory(s: Session): List<Msg> = s.msgs.filter { it.errorCode.isEmpty() && it.content != "正在思考…" && !it.content.startsWith("正在调用工具") }.takeLast(30)
    private fun buildToolSchemas(): JSONArray {
        val out = JSONArray()
        fun fn(name: String, desc: String, props: JSONObject, required: List<String>) {
            out.put(JSONObject().put("type", "function").put("function", JSONObject().put("name", name).put("description", desc).put("parameters", JSONObject().put("type", "object").put("properties", props).put("required", JSONArray(required)))))
        }
        if (pluginCfg.contains("web_search")) fn("web_search", "搜索实时网页信息，返回标题、链接和摘要。需要最新事实、天气、行情、新闻或不确定的信息时使用。", JSONObject().put("query", JSONObject().put("type", "string").put("description", "搜索关键词")), listOf("query"))
        if (pluginCfg.contains("fetch_url")) fn("fetch_url", "打开一个 http/https 网址并提取可读正文。适合读取搜索结果或用户给出的具体页面。", JSONObject().put("url", JSONObject().put("type", "string").put("description", "要读取的网址")).put("max_chars", JSONObject().put("type", "integer").put("description", "最多返回字符数，默认 4000")), listOf("url"))
        if (pluginCfg.contains("save_memory")) fn("save_memory", "把用户明确希望长期记住的事实写入本机长期记忆，之后的普通对话会自动带上；不要保存一次性内容或敏感密钥。", JSONObject().put("text", JSONObject().put("type", "string").put("description", "一条简洁、独立的长期事实")), listOf("text"))
        return out
    }
    private fun htmlUnescape(s: String): String {
        var t = s
        t = t.replace(Regex("(?i)<!\\[CDATA\\[(.*?)]]>"), "$1")
        val map = mapOf("&amp;" to "&", "&lt;" to "<", "&gt;" to ">", "&quot;" to "\"", "&#39;" to "'", "&#x27;" to "'", "&nbsp;" to " ", "&#160;" to " ")
        map.forEach { (k, v) -> t = t.replace(k, v, ignoreCase = true) }
        t = t.replace(Regex("&#(\\d+);")) { m -> runCatching { m.groupValues[1].toInt().toChar().toString() }.getOrDefault(m.value) }
        t = t.replace(Regex("&#x([0-9a-fA-F]+);")) { m -> runCatching { m.groupValues[1].toInt(16).toChar().toString() }.getOrDefault(m.value) }
        return t
    }
    private fun stripHtml(s: String): String {
        var t = s.replace(Regex("(?is)<script.*?</script>|<style.*?</style>|<noscript.*?</noscript>|<svg.*?</svg>"), " ")
        t = t.replace(Regex("(?is)<[^>]+>"), " ")
        return htmlUnescape(t).replace(Regex("\\s+"), " ").trim()
    }
    private fun httpGetText(urlStr: String, timeoutMs: Int = 15000): Pair<Int, String> {
        val c = URL(urlStr).openConnection() as HttpURLConnection
        c.requestMethod = "GET"; c.connectTimeout = timeoutMs; c.readTimeout = timeoutMs
        c.setRequestProperty("User-Agent", "Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 Chrome/131 Safari/537.36")
        c.setRequestProperty("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6")
        c.instanceFollowRedirects = true
        val code = c.responseCode
        val stream = if (code in 200..299) c.inputStream else c.errorStream
        val txt = stream?.bufferedReader(Charsets.UTF_8)?.use { br -> val sb = StringBuilder(); val buf = CharArray(4096); while (sb.length < 600_000) { val n = br.read(buf); if (n < 0) break; sb.append(buf, 0, n) }; sb.toString() } ?: ""
        c.disconnect()
        return code to txt
    }
    private fun webSearchText(query: String, count: Int): String {
        val n = count.coerceIn(1, 8); val q = URLEncoder.encode(query, "UTF-8")
        val out = ArrayList<String>()
        val bingUrls = listOf("https://www.bing.com/search?format=rss&q=$q", "https://cn.bing.com/search?format=rss&q=$q")
        for (u in bingUrls) {
            runCatching {
                val (code, xml) = httpGetText(u, 12000)
                if (code in 200..299 && xml.contains("<item")) {
                    val items = Regex("(?is)<item>(.*?)</item>").findAll(xml).take(n)
                    items.forEach { m ->
                        val body = m.groupValues[1]
                        val title = htmlUnescape(Regex("(?is)<title>(.*?)</title>").find(body)?.groupValues?.get(1)?.trim().orEmpty())
                        val link = Regex("(?is)<link>(.*?)</link>").find(body)?.groupValues?.get(1)?.trim().orEmpty()
                        val desc = stripHtml(Regex("(?is)<description>(.*?)</description>").find(body)?.groupValues?.get(1) ?: "").take(220)
                        if (title.isNotBlank() && link.isNotBlank()) out.add("${out.size + 1}. $title\n   $link\n   $desc")
                    }
                }
            }
            if (out.isNotEmpty()) break
        }
        if (out.isEmpty()) runCatching {
            val (code, html) = httpGetText("https://html.duckduckgo.com/html/?q=$q", 15000)
            if (code in 200..299) {
                val links = Regex("(?is)class=\"result__a\"[^>]*href=\"([^\"]+)\"[^>]*>(.*?)</a>").findAll(html).take(n).toList()
                val snips = Regex("(?is)class=\"result__snippet\"[^>]*>(.*?)</(?:a|div)>").findAll(html).map { stripHtml(it.groupValues[1]) }.toList()
                links.forEachIndexed { i, m ->
                    var url = htmlUnescape(m.groupValues[1])
                    val uddg = Regex("[?&]uddg=([^&]+)").find(url)?.groupValues?.get(1)
                    if (uddg != null) url = java.net.URLDecoder.decode(uddg, "UTF-8")
                    val title = stripHtml(m.groupValues[2]).ifBlank { url }
                    val sn = snips.getOrElse(i) { "" }.take(220)
                    out.add("${i + 1}. $title\n   $url\n   $sn")
                }
            }
        }
        if (out.isEmpty()) return "搜索「$query」失败：未获取到结果（可能是网络不可达或被搜索站点限流）。"
        return "搜索「$query」的结果：\n" + out.joinToString("\n")
    }
    private fun fetchUrlText(url: String, maxChars: Int): String {
        val u = url.trim()
        if (!u.startsWith("http://") && !u.startsWith("https://")) return "错误：只支持 http/https 网址"
        val (code, body) = httpGetText(u, 18000)
        if (code !in 200..299) return "读取失败：HTTP $code（$u）"
        val txt = stripHtml(body).take(maxChars.coerceIn(400, 8000))
        return if (txt.isBlank()) "页面没有可提取的正文（可能是纯脚本渲染页面）：$u" else "网页正文（$u）：\n$txt"
    }
    private fun executeNativeTool(name: String, argsJson: String): String {
        val args = runCatching { JSONObject(argsJson.ifBlank { "{}" }) }.getOrElse { JSONObject() }
        return when (name) {
            "web_search" -> { if (!pluginCfg.contains("web_search")) "插件未启用" else webSearchText(args.optString("query", "").trim(), args.optInt("count", 5)) }
            "fetch_url" -> { if (!pluginCfg.contains("fetch_url")) "插件未启用" else fetchUrlText(args.optString("url", ""), args.optInt("max_chars", 4000)) }
            "save_memory" -> {
                if (!pluginCfg.contains("save_memory")) "插件未启用"
                else {
                    val text = args.optString("text", "").trim().take(500)
                    if (text.isBlank()) "错误：text 为空"
                    else if (memories.contains(text)) "这条记忆已经存在，无需重复保存"
                    else { runOnUiThread { memories.add(text); saveAll(); if (page == 5) render() }; "已保存到本机长期记忆：$text" }
                }
            }
            else -> "未知插件工具：$name"
        }
    }
    private fun cancelGeneration() { if (sending) { cancelRequested = true; runCatching { activeConn?.disconnect() } } }
    private fun buildAnthropicMessages(history: List<Msg>): JSONArray {
        val out = JSONArray()
        fun append(role: String, blocks: JSONArray) {
            if (blocks.length() == 0) return
            val last = if (out.length() > 0) out.optJSONObject(out.length() - 1) else null
            if (last != null && last.optString("role") == role) {
                val arr = last.optJSONArray("content") ?: JSONArray().also { last.put("content", it) }
                for (i in 0 until blocks.length()) arr.put(blocks.get(i))
            } else out.put(JSONObject().put("role", role).put("content", blocks))
        }
        history.forEach { m ->
            if (m.role != "user" && m.role != "assistant") return@forEach
            val blocks = JSONArray()
            if (m.content.isNotBlank()) blocks.put(JSONObject().put("type", "text").put("text", m.content))
            if (m.role == "user" && m.image.isNotBlank()) {
                val f = File(m.image)
                if (f.exists()) {
                    val b64 = runCatching { Base64.encodeToString(f.readBytes(), Base64.NO_WRAP) }.getOrNull()
                    if (b64 != null) {
                        val mt = when (f.name.substringAfterLast('.', "").lowercase()) { "png" -> "image/png"; "webp" -> "image/webp"; else -> "image/jpeg" }
                        val ib = JSONObject().put("type", "image").put("source", JSONObject().put("type", "base64").put("media_type", mt).put("data", b64))
                        val merged = JSONArray(); merged.put(ib)
                        for (i in 0 until blocks.length()) merged.put(blocks.get(i))
                        append("user", merged); return@forEach
                    }
                }
            }
            append(m.role, blocks)
        }
        return out
    }
    private fun buildAnthropicTools(): JSONArray {
        val out = JSONArray(); val oa = buildToolSchemas()
        for (i in 0 until oa.length()) {
            val fn = oa.optJSONObject(i)?.optJSONObject("function") ?: continue
            out.put(JSONObject().put("name", fn.optString("name")).put("description", fn.optString("description")).put("input_schema", fn.optJSONObject("parameters") ?: JSONObject().put("type", "object").put("properties", JSONObject())))
        }
        return out
    }
    private fun sendPrompt(raw: String, appendUser: Boolean = true, image: String? = null) {
        val prompt = raw.trim(); if (prompt.isEmpty() || sending) return
        if (usingAccount()) { sendAccountPrompt(prompt, appendUser, image); return }
        sendOpenAiPrompt(raw, appendUser, image)
    }
    private fun sendAccountPrompt(prompt: String, appendUser: Boolean, image: String?) {
        val tok = accountToken()
        if (tok.isEmpty()) { toast("请先登录 DeepSeek 账号"); page = 7; render(); return }
        DshRuntime.writeAccountCredential(this, tok)
        val s = cur()
        if (appendUser) addMsg(s, Msg("user", prompt, image = image.orEmpty()))
        if (s.title == "新会话") s.title = prompt.replace("\n", " ").take(20)
        val asst = Msg("assistant", "正在启动官方 DSH 运行时…"); addMsg(s, asst)
        sending = true; cancelRequested = false; chatTab = 0; render()
        val custom = getSharedPreferences(PREFS, MODE_PRIVATE).getString("custom", "")?.trim().orEmpty()
        val model = if (custom.isNotEmpty()) custom else effectiveModel(prompt)
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        thread {
            fun ui(f: () -> Unit) { runOnUiThread { f(); if (!isFinishing && !isDestroyed) render() } }
            val ok = DshRuntime.query(applicationContext, s.id, "deepseek-account", model, "", prompt, image, permIds[permPreset.coerceIn(0, 2)], s.teamEnabled) { msg ->
                val params = msg.optJSONObject("params") ?: return@query
                val sid = params.optString("sessionId", s.id)
                if (sid != s.id) return@query
                when (msg.optString("method")) {
                    "session.event" -> {
                        val ev = params.optJSONObject("event") ?: return@query
                        val data = ev.optJSONObject("data") ?: JSONObject()
                        when (ev.optString("type")) {
                            "assistant/message" -> {
                                val content = data.optJSONObject("message")?.optJSONArray("content") ?: JSONArray()
                                val tx = StringBuilder(); val rz = StringBuilder()
                                for (i in 0 until content.length()) { val b = content.optJSONObject(i) ?: continue; when (b.optString("type")) { "text" -> tx.append(b.optString("text")); "reasoning" -> rz.append(b.optString("text")) } }
                                if (tx.isNotEmpty()) asst.content = tx.toString()
                                if (rz.isNotEmpty()) asst.reasoning = rz.toString()
                                val u = data.optJSONObject("usage")
                                if (u != null && u.optInt("inputTokens", 0) + u.optInt("outputTokens", 0) > 0) {
                                    val inp = u.optInt("inputTokens", 0); val outp = u.optInt("outputTokens", 0); val cached = u.optInt("cacheReadTokens", 0)
                                    s.statIn += inp; s.statOut += outp; s.statCache += cached
                                    p.edit().putLong("real_tokens_in", p.getLong("real_tokens_in", 0) + inp).putLong("real_tokens_out", p.getLong("real_tokens_out", 0) + outp).apply()
                                    asst.toolTrace = "官方运行时用量：输入 $inp · 输出 $outp tokens" + (if (cached > 0) " · 缓存读取 $cached" else "")
                                }
                                ui { if (asst.content == "正在启动官方 DSH 运行时…") asst.content = "正在思考…" }
                            }
                            "tool/call" -> {
                                val line = "• " + data.optString("name") + "(" + data.optString("arguments").take(180) + ")"
                                asst.toolTrace = (if (asst.toolTrace.isBlank()) "" else asst.toolTrace + "\n") + line
                                if (asst.content == "正在启动官方 DSH 运行时…" || asst.content.isBlank()) asst.content = "正在调用工具…"
                                ui {}
                            }
                            "tool/result" -> {
                                val r = data.optString("result").ifBlank { data.optString("content") }.replace("\n", " ").take(200)
                                if (r.isNotBlank()) asst.toolTrace += "\n  → $r"
                                ui {}
                            }
                            "turn/end" -> {
                                val reason = data.opt("reason")?.toString().orEmpty()
                                if (reason.isNotBlank() && reason != "completed" && reason != "stop" && reason != "\"completed\"" && asst.errorCode.isEmpty()) {
                                    val ej = runCatching { if (reason.trim().startsWith("{")) JSONObject(reason).optJSONObject("error") else null }.getOrNull()
                                    val code = ej?.optString("code").orEmpty()
                                    val message = ej?.optString("message").orEmpty()
                                    val status = ej?.optInt("status", 0) ?: 0
                                    when {
                                        code == "ACCOUNT_QUOTA" || status == 402 || message.contains("Insufficient Balance", true) -> {
                                            asst.errorCode = "ACCOUNT_QUOTA"; asst.errorMsg = "当前请求的额度已用尽"
                                            refreshAccountDetails()
                                        }
                                        code == "ACCOUNT_UNAUTHORIZED" || status == 401 -> { asst.errorCode = "登录已失效"; asst.errorMsg = "DeepSeek 账号登录已失效，请到设置页重新登录。" }
                                        message.isNotBlank() -> { asst.errorCode = if (code.isNotBlank()) code else "请求失败"; asst.errorMsg = message.take(240) }
                                        else -> { asst.errorCode = "请求失败"; asst.errorMsg = reason.replace("\n", " ").take(240) }
                                    }
                                    if (asst.content == "正在启动官方 DSH 运行时…" || asst.content == "正在思考…" || asst.content.startsWith("正在调用工具")) asst.content = ""
                                }
                            }
                        }
                    }
                    "session.status" -> {
                        if (params.optString("status") == "idle") ui { sending = false; cancelRequested = false; saveAll() }
                    }
                    "session.query.completed" -> ui {
                        val fr = params.optString("finalResponse"); if (fr.isNotBlank() && asst.content.isBlank()) asst.content = fr
                        if (asst.content == "正在启动官方 DSH 运行时…" || asst.content == "正在思考…" || asst.content.startsWith("正在调用工具")) asst.content = ""
                        asst.errorCode = if (params.optString("finishReason") == "error") "DSH_ERROR" else asst.errorCode
                        sending = false; saveAll()
                    }
                }
            }
            if (!ok) {
                ui { asst.errorCode = "DSH_RUNTIME"; asst.errorMsg = "官方 DSH 运行时启动失败：" + DshRuntime.lastError.take(500); asst.content = ""; sending = false; saveAll() }
            }
        }
    }
    private fun sendAccountPromptDirect(prompt: String, appendUser: Boolean, image: String?) {
        val p = getSharedPreferences(PREFS, MODE_PRIVATE); val tok = accountToken()
        if (tok.isEmpty()) { toast("请先登录 DeepSeek 账号"); page = 7; render(); return }
        val s = cur()
        if (appendUser) addMsg(s, Msg("user", prompt, image = image.orEmpty()))
        if (s.title == "新会话") s.title = prompt.replace("\n", " ").take(20)
        val asst = Msg("assistant", "正在思考…"); addMsg(s, asst)
        sending = true; cancelRequested = false; chatTab = 0; render()
        val custom = p.getString("custom", "")?.trim().orEmpty()
        val model = if (custom.isNotEmpty()) custom else effectiveModel(prompt)
        val tools = if (s.isPrivate) JSONArray() else buildAnthropicTools()
        val history = s.msgs.dropLast(1).filter { it.errorCode.isEmpty() && it.content != "正在思考…" && !it.content.startsWith("正在调用工具") }.takeLast(30)
        thread {
            var lastUi = 0L
            fun pushUi() { val now = System.currentTimeMillis(); if (now - lastUi > 140) { lastUi = now; runOnUiThread { render() } } }
            fun clearPlaceholder() { if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = "" }
            try {
                val messages = buildAnthropicMessages(history)
                val sysText = buildSystemParts(s).joinToString("\n\n")
                val effort = when (reasoningEffort) { "low" -> "low"; "max" -> "max"; "off" -> "off"; else -> "high" }
                var round = 0; var done = false; var failed = false
                while (!done && !failed && round < 5 && !cancelRequested) {
                    round++
                    val body = JSONObject().put("model", model).put("stream", true).put("max_tokens", 32000).put("messages", messages)
                    if (effort == "off") body.put("thinking", JSONObject().put("type", "disabled"))
                    else body.put("thinking", JSONObject().put("type", "enabled")).put("output_config", JSONObject().put("effort", effort))
                    if (sysText.isNotBlank()) body.put("system", sysText)
                    if (tools.length() > 0) body.put("tools", tools)
                    val c = URL("$ACCOUNT_INFERENCE/anthropic/v1/messages").openConnection() as HttpURLConnection
                    activeConn = c
                    c.requestMethod = "POST"; c.connectTimeout = 25000; c.readTimeout = 300000; c.doOutput = true
                    c.instanceFollowRedirects = false
                    c.setRequestProperty("Content-Type", "application/json"); c.setRequestProperty("Accept", "text/event-stream")
                    c.setRequestProperty("anthropic-version", "2023-06-01")
                    val anonId = p.getString("anon_user_id", "").orEmpty().ifBlank { UUID.randomUUID().toString().also { p.edit().putString("anon_user_id", it).apply() } }
                    c.setRequestProperty("x-deepseek-harness-user-id", anonId)
                    accountHeaders(tok).forEach { (k, v) -> if (k != "content-type") c.setRequestProperty(k, v) }
                    c.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
                    val code = c.responseCode
                    val stream = if (code in 200..299) c.inputStream else c.errorStream
                    if (code !in 200..299) {
                        val errText = runCatching { stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: "" }.getOrDefault("")
                        val o = runCatching { JSONObject(errText) }.getOrNull()
                        val er = o?.optJSONObject("error")
                        val em = er?.optString("message", "")?.ifBlank { null } ?: o?.optString("message", "")?.ifBlank { null } ?: errText.take(300).ifBlank { "HTTP $code" }
                        if (code == 401) {
                            p.edit().remove("account_token").apply()
                            asst.errorCode = "ACCOUNT_TOKEN_INVALID"; asst.errorMsg = "DeepSeek 账号登录已失效，请到设置页重新登录。"
                        } else {
                            asst.errorCode = if (code == 402) "ACCOUNT_QUOTA" else "HTTP_$code"; asst.errorMsg = if (code == 402) "当前请求的额度已用尽" else em
                        }
                        clearPlaceholder(); failed = true; break
                    }
                    val blocks = HashMap<Int, AnthBlock>(); val toolCalls = ArrayList<AnthBlock>()
                    var roundContent = ""; var roundReasoning = ""; var roundThinkSig = ""; var stopReason = ""
                    stream?.bufferedReader(Charsets.UTF_8)?.use { br ->
                        while (!cancelRequested) {
                            val line = br.readLine() ?: break
                            if (!line.startsWith("data:")) continue
                            val data = line.substring(5).trim(); if (data.isEmpty() || data == "[DONE]") continue
                            val o = runCatching { JSONObject(data) }.getOrNull() ?: continue
                            when (o.optString("type")) {
                                "error" -> {
                                    val er = o.optJSONObject("error")
                                    asst.errorCode = er?.optString("code", "STREAM_ERROR")?.ifBlank { "STREAM_ERROR" } ?: "STREAM_ERROR"
                                    asst.errorMsg = er?.optString("message", "模型流返回错误") ?: "模型流返回错误"
                                    clearPlaceholder(); failed = true
                                }
                                "content_block_start" -> {
                                    val idx = o.optInt("index", -1); val cb = o.optJSONObject("content_block") ?: continue
                                    if (idx < 0) continue
                                    val b = AnthBlock(cb.optString("type"), cb.optString("id", ""), cb.optString("name", "")); b.initialInput = cb.optJSONObject("input")
                                    blocks[idx] = b
                                    if (b.type == "text") { val t = cb.optString("text", ""); if (t.isNotEmpty()) { clearPlaceholder(); asst.content += t; roundContent += t; pushUi() } }
                                    if (b.type == "thinking") { val t = cb.optString("thinking", ""); if (t.isNotEmpty()) { clearPlaceholder(); asst.reasoning += t; roundReasoning += t; pushUi() } }
                                    if (b.type == "tool_use") { if (asst.content == "正在思考…") asst.content = "正在调用工具…"; pushUi() }
                                }
                                "content_block_delta" -> {
                                    val b = blocks[o.optInt("index", -1)] ?: continue; val d = o.optJSONObject("delta") ?: continue
                                    when (d.optString("type")) {
                                        "text_delta" -> { val t = d.optString("text", ""); if (t.isNotEmpty()) { clearPlaceholder(); asst.content += t; roundContent += t; pushUi() } }
                                        "thinking_delta" -> { val t = d.optString("thinking", ""); if (t.isNotEmpty()) { clearPlaceholder(); asst.reasoning += t; roundReasoning += t; pushUi() } }
                                        "signature_delta" -> b.sig.append(d.optString("signature", ""))
                                        "input_json_delta" -> b.json.append(d.optString("partial_json", ""))
                                    }
                                }
                                "content_block_stop" -> {
                                    val b = blocks[o.optInt("index", -1)] ?: continue
                                    if (b.type == "tool_use") toolCalls.add(b)
                                    if (b.type == "thinking" && b.sig.isNotEmpty()) roundThinkSig += b.sig.toString()
                                }
                                "message_delta" -> { val d = o.optJSONObject("delta"); if (d != null) stopReason = d.optString("stop_reason", stopReason) }
                            }
                        }
                    }
                    activeConn = null
                    pushUi()
                    if (cancelRequested || failed) break
                    if (toolCalls.isNotEmpty()) {
                        val assistantBlocks = JSONArray()
                        if (roundReasoning.isNotEmpty()) { val tb = JSONObject().put("type", "thinking").put("thinking", roundReasoning); if (roundThinkSig.isNotEmpty()) tb.put("signature", roundThinkSig); assistantBlocks.put(tb) }
                        if (roundContent.isNotEmpty()) assistantBlocks.put(JSONObject().put("type", "text").put("text", roundContent))
                        val results = JSONArray()
                        val orderedCalls = toolCalls.sortedBy { tc -> blocks.entries.firstOrNull { it.value === tc }?.key ?: 0 }
                        for (tc in orderedCalls) {
                            val rawArgs = tc.json.toString().ifBlank { tc.initialInput?.toString() ?: "{}" }
                            val input = runCatching { JSONObject(rawArgs) }.getOrElse { JSONObject() }
                            assistantBlocks.put(JSONObject().put("type", "tool_use").put("id", tc.id).put("name", tc.name).put("input", input))
                            asst.toolTrace += (if (asst.toolTrace.isBlank()) "" else "\n") + "• ${tc.name}(${rawArgs.take(200)})"
                            val result = executeNativeTool(tc.name, rawArgs)
                            asst.toolTrace += "\n  → " + result.replace("\n", " ").take(240)
                            results.put(JSONObject().put("type", "tool_result").put("tool_use_id", tc.id).put("content", result))
                        }
                        messages.put(JSONObject().put("role", "assistant").put("content", assistantBlocks))
                        messages.put(JSONObject().put("role", "user").put("content", results))
                        if (asst.content.isBlank() || asst.content == "正在调用工具…") asst.content = "正在调用工具…"
                        runOnUiThread { render() }
                        if (round >= 4) { asst.errorCode = "TOOL_LOOP_LIMIT"; asst.errorMsg = "插件工具调用轮次过多，已停止"; break }
                        continue
                    }
                    if (asst.content.isBlank() || asst.content == "正在思考…" || asst.content == "正在调用工具…") {
                        if (asst.reasoning.isBlank() && asst.errorCode.isEmpty()) { asst.errorCode = "EMPTY_RESPONSE"; asst.errorMsg = if (stopReason == "refusal") "DeepSeek 拒绝了本次请求" else "模型返回为空（stop_reason=${stopReason.ifBlank { "unknown" }}）" }
                        if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""
                    }
                    done = true
                }
            } catch (e: Throwable) {
                if (cancelRequested) { asst.errorCode = "STOPPED"; asst.errorMsg = "已停止生成" } else { asst.errorCode = "NETWORK_ERROR"; asst.errorMsg = "网络错误：${e.message ?: e.javaClass.simpleName}" }
            } finally { activeConn = null }
            runOnUiThread {
                if (cancelRequested) { asst.errorCode = "STOPPED"; asst.errorMsg = "已停止生成" }
                if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""
                sending = false; cancelRequested = false; s.updated = System.currentTimeMillis(); saveAll(); render()
                if (autoTts && asst.content.isNotBlank() && asst.errorCode.isEmpty()) { speak(asst.content, s.id + ":" + (s.msgs.size - 1)); render() }
            }
        }
    }
    private fun sendOpenAiPrompt(raw: String, appendUser: Boolean = true, image: String? = null) {
        val prompt = raw.trim()
        if (prompt.isEmpty() || sending) return
        val p = getSharedPreferences(PREFS, MODE_PRIVATE)
        val ep = endpoints.getOrNull(activeEndpoint)
        val key = (ep?.key ?: p.getString("key", "") ?: "").trim()
        val base = (ep?.base ?: p.getString("base", "https://api.deepseek.com/v1") ?: "https://api.deepseek.com/v1").trim().trimEnd('/')
        if (key.isEmpty()) { toast(if (ep != null) "服务「${ep.name}」未填写 API Key，请重新添加" else "请先填写 API Key"); page = 7; render(); return }
        val s = cur()
        if (appendUser) addMsg(s, Msg("user", prompt, image = image.orEmpty()))
        if (s.title == "新会话") s.title = prompt.replace("\n", " ").take(20)
        val asst = Msg("assistant", "正在思考…")
        addMsg(s, asst)
        sending = true; cancelRequested = false; chatTab = 0; render()
        val custom = p.getString("custom", "")?.trim().orEmpty()
        val model = if (custom.isNotEmpty()) custom else effectiveModel(prompt)
        val toolSchemas = if (s.isPrivate) JSONArray() else buildToolSchemas()
        val history = s.msgs.dropLast(1).filter { it.errorCode.isEmpty() && it.content != "正在思考…" && !it.content.startsWith("正在调用工具") }.takeLast(30)
        thread {
            var lastUi = 0L
            try {
                val chat = JSONArray()
                val sysParts = buildSystemParts(s)
                if (sysParts.isNotEmpty()) chat.put(JSONObject().put("role", "system").put("content", sysParts.joinToString("\n\n")))
                history.forEach { chat.put(JSONObject().put("role", it.role).put("content", apiContent(it))) }
                var round = 0; var done = false; var sawError = false
                while (!done && !sawError && round < 5 && !cancelRequested) {
                    round++
                    val body = JSONObject().put("model", model).put("messages", chat).put("stream", true)
                    if (toolSchemas.length() > 0) { body.put("tools", toolSchemas); body.put("tool_choice", "auto") }
                    val c = URL("$base/chat/completions").openConnection() as HttpURLConnection
                    activeConn = c
                    c.requestMethod = "POST"; c.connectTimeout = 25000; c.readTimeout = 180000; c.doOutput = true
                    c.setRequestProperty("Content-Type", "application/json"); c.setRequestProperty("Accept", "text/event-stream"); c.setRequestProperty("Authorization", "Bearer $key")
                    c.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
                    val code = c.responseCode
                    val stream = if (code in 200..299) c.inputStream else c.errorStream
                    val rawText = StringBuilder(); var errText = ""
                    val tcIds = HashMap<Int, String>(); val tcNames = HashMap<Int, String>(); val tcArgs = HashMap<Int, StringBuilder>()
                    var finishReason = ""; var roundContent = ""; var roundReasoning = ""
                    if (code in 200..299 && stream != null) {
                        val br = stream.bufferedReader(Charsets.UTF_8)
                        while (!cancelRequested) {
                            val line = br.readLine() ?: break
                            val l = line.trim(); if (l.isEmpty()) continue
                            if (l.startsWith("data:")) {
                                val data = l.substring(5).trim()
                                if (data == "[DONE]") break
                                val o = runCatching { JSONObject(data) }.getOrNull() ?: continue
                                val er = o.optJSONObject("error")
                                if (er != null) { asst.errorCode = er.optString("code", er.optString("type", "ERROR")); asst.errorMsg = er.optString("message", er.toString()); sawError = true; break }
                                val ch = o.optJSONArray("choices")
                                if (ch != null && ch.length() > 0) {
                                    val choice = ch.getJSONObject(0); finishReason = choice.optString("finish_reason", finishReason)
                                    val d = choice.optJSONObject("delta") ?: JSONObject()
                                    val rc = d.optString("reasoning_content", ""); val ct = d.optString("content", "")
                                    if (rc.isNotEmpty()) { if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""; asst.reasoning += rc; roundReasoning += rc }
                                    if (ct.isNotEmpty()) { if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""; asst.content += ct; roundContent += ct }
                                    val tcs = d.optJSONArray("tool_calls")
                                    if (tcs != null) for (i in 0 until tcs.length()) {
                                        val tc = tcs.optJSONObject(i) ?: continue; val idx = tc.optInt("index", i)
                                        tc.optString("id", "").takeIf { it.isNotBlank() }?.let { tcIds[idx] = it }
                                        val fn = tc.optJSONObject("function")
                                        if (fn != null) { fn.optString("name", "").takeIf { it.isNotBlank() }?.let { tcNames[idx] = it }; fn.optString("arguments", "").takeIf { it.isNotEmpty() }?.let { tcArgs.getOrPut(idx) { StringBuilder() }.append(it) } }
                                    }
                                    if (rc.isNotEmpty() || ct.isNotEmpty() || tcs != null) { val now = System.currentTimeMillis(); if (now - lastUi > 140) { lastUi = now; runOnUiThread { render() } } }
                                }
                            } else if (l.startsWith("{")) rawText.append(l)
                        }
                        br.close()
                    } else if (stream != null) { errText = stream.bufferedReader(Charsets.UTF_8).use { it.readText() } }
                    activeConn = null
                    if (cancelRequested) break
                    if (code !in 200..299) {
                        val o = runCatching { JSONObject(errText) }.getOrNull(); val er = o?.optJSONObject("error")
                        val em = er?.optString("message") ?: errText.take(300).ifBlank { "HTTP $code" }
                        var ec = er?.optString("code", "") ?: ""
                        if (ec.isEmpty()) ec = if (code == 402 || em.contains("quota", true) || em.contains("余额", true) || em.contains("额度", true)) "ACCOUNT_QUOTA" else "HTTP_$code"
                        asst.errorCode = ec; asst.errorMsg = if (ec == "ACCOUNT_QUOTA" || code == 402) "当前请求的额度已用尽" else em; if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""; sawError = true; break
                    }
                    if (sawError) break
                    if (tcArgs.isNotEmpty() || tcIds.isNotEmpty()) {
                        val turns = tcArgs.keys.sorted(); val tcArr = JSONArray(); val pending = ArrayList<Triple<String, String, String>>()
                        for (idx in turns) {
                            val id = tcIds[idx] ?: ("call_${round}_$idx"); val name = tcNames[idx] ?: "unknown"; val a = tcArgs[idx]?.toString() ?: "{}"
                            tcArr.put(JSONObject().put("id", id).put("type", "function").put("function", JSONObject().put("name", name).put("arguments", a)))
                            pending.add(Triple(id, name, a))
                        }
                        val assistantMsg = JSONObject().put("role", "assistant").put("content", roundContent).put("tool_calls", tcArr)
                        if (roundReasoning.isNotEmpty()) assistantMsg.put("reasoning_content", roundReasoning)
                        chat.put(assistantMsg)
                        for ((id, name, a) in pending) {
                            asst.toolTrace += (if (asst.toolTrace.isBlank()) "" else "\n") + "• $name(${a.take(200)})"
                            val result = executeNativeTool(name, a)
                            asst.toolTrace += "\n  → " + result.replace("\n", " ").take(240)
                            chat.put(JSONObject().put("role", "tool").put("tool_call_id", id).put("name", name).put("content", result))
                        }
                        if (asst.content.isBlank() || asst.content == "正在思考…") asst.content = "正在调用工具…"
                        runOnUiThread { render() }
                        if (round >= 4) { asst.errorCode = "TOOL_LOOP_LIMIT"; asst.errorMsg = "插件工具调用轮次过多，已停止"; break }
                        continue
                    }
                    if (asst.content.isBlank() && asst.reasoning.isBlank() && asst.errorCode.isEmpty()) {
                        val allJson = rawText.toString()
                        if (allJson.isNotBlank()) {
                            runCatching {
                                val o = JSONObject(allJson); val msg = o.getJSONArray("choices").getJSONObject(0).getJSONObject("message")
                                asst.content = msg.optString("content", ""); asst.reasoning = msg.optString("reasoning_content", "")
                            }.onFailure { asst.errorCode = "PARSE_ERROR"; asst.errorMsg = "响应解析失败：${allJson.take(200)}" }
                        } else { asst.errorCode = "EMPTY_RESPONSE"; asst.errorMsg = "模型返回为空" }
                    }
                    done = true
                }
            } catch (e: Throwable) {
                if (cancelRequested) { asst.errorCode = "STOPPED"; asst.errorMsg = "已停止生成" } else { asst.errorCode = "NETWORK_ERROR"; asst.errorMsg = "网络错误：${e.message ?: e.javaClass.simpleName}" }
            } finally { activeConn = null }
            runOnUiThread {
                if (cancelRequested) { asst.errorCode = "STOPPED"; asst.errorMsg = "已停止生成" }
                if (asst.content == "正在思考…" || asst.content == "正在调用工具…") asst.content = ""
                sending = false; cancelRequested = false; s.updated = System.currentTimeMillis(); saveAll(); render()
                if (autoTts && asst.content.isNotBlank() && asst.errorCode.isEmpty()) { speak(asst.content, s.id + ":" + (s.msgs.size - 1)); render() }
            }
        }
    }
    private fun regenerate() {
        if (sending) return; val s = cur(); val lastUser = s.msgs.lastOrNull { it.role == "user" } ?: return
        while (s.msgs.isNotEmpty() && s.msgs.last().role == "assistant") s.msgs.removeAt(s.msgs.size - 1)
        sendPrompt(lastUser.content.ifBlank { "请描述这张图片。" }, appendUser = false, image = lastUser.image)
    }
    override fun onBackPressed() {
        if (voiceDialog != null) { voiceDialog?.dismiss(); return }
        if (privateMode) { exitPrivate(); return }
        if (drawerOpen) { drawerOpen = false; render() } else if (page != 0) { page = 0; render() } else if (chatTab == 1) { chatTab = 0; render() } else super.onBackPressed()
    }
    override fun onSaveInstanceState(outState: Bundle) { super.onSaveInstanceState(outState); outState.putInt("page", page); outState.putBoolean("drawerOpen", drawerOpen) }
    override fun onRestoreInstanceState(savedInstanceState: Bundle) { super.onRestoreInstanceState(savedInstanceState) }
    override fun onDestroy() { runCatching { recognizer?.destroy() }; runCatching { tts?.stop(); tts?.shutdown() }; super.onDestroy() }
}
