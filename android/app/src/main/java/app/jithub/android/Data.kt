package app.jithub.android

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

data class DlInfo(val url: String, val name: String, val size: Long, val file: Boolean)

data class AppInfo(
    val fullName: String,
    val owner: String,
    val name: String,
    val title: String,
    val summary: String,
    val groups: List<String>,
    val description: String,
    val stars: Long,
    val forks: Long,
    val license: String,
    val language: String,
    val topics: List<String>,
    val homepage: String,
    val url: String,
    val pushedAt: String,
    val version: String,
    val icon: String,
    val avatar: String,
    val screenshots: List<String>,
    val downloads: Map<String, DlInfo>,
    val localIcon: Boolean,
) {
    fun dl(platform: String): DlInfo? = downloads[platform]?.takeIf { it.file && it.url.isNotEmpty() }
    fun platforms(): List<Pair<String, String>> = Repo.PLATFORMS.filter { dl(it.first) != null }
    fun webUrl(): String? = downloads["web"]?.takeIf { it.url.isNotEmpty() }?.url
}

data class TopicOption(val repo: String, val license: String, val language: String, val effort: String, val fit: String, val limit: String)
data class Topic(val title: String, val brands: List<String>, val terms: List<String>, val options: List<TopicOption>)
data class IssueProject(val repo: String, val category: String, val summary: String)
data class Issue(val number: Int, val projects: List<IssueProject>)

object Repo {
    val PLATFORMS = listOf(
        "linux" to "Linux", "windows" to "Windows", "macos" to "macOS",
        "android" to "Android", "ios" to "iOS", "web" to "Web",
    )
    val CATS = listOf(
        "ai" to "人工智能", "developer" to "开发工具", "productivity" to "效率办公", "media" to "影音播放",
        "privacy" to "安全隐私", "system" to "系统工具", "servers" to "服务器", "network" to "网络传输",
        "communication" to "聊天社交", "graphics" to "图形设计", "reading" to "阅读资讯", "games" to "游戏娱乐",
        "other" to "其他应用",
    )

    @Volatile
    private var loaded = false
    var apps: List<AppInfo> = emptyList()
    var topics: List<Topic> = emptyList()
    var issues: List<Issue> = emptyList()
    var generatedAt: String = ""
    val index = HashMap<String, Int>()
    private val haystacks = HashMap<String, String>()

    @Synchronized
    fun load(ctx: Context, force: Boolean = false) {
        if (loaded && !force) return
        val synced = File(ctx.filesDir, "catalog.json")
        val appsJson: String = try {
            if (synced.exists() && synced.length() > 1000) synced.readText() else ctx.assets.open("apps.json").bufferedReader().use { it.readText() }
        } catch (e: Exception) {
            ctx.assets.open("apps.json").bufferedReader().use { it.readText() }
        }
        try {
            val root = JSONObject(appsJson)
            generatedAt = root.optString("generatedAt")
            val arr = root.getJSONArray("apps")
            val list = ArrayList<AppInfo>(arr.length())
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                list.add(parseApp(o))
            }
            apps = list
            index.clear()
            haystacks.clear()
            list.forEachIndexed { i, a -> index[a.fullName.lowercase()] = i }
        } catch (e: Exception) {
            apps = emptyList()
        }
        if (topics.isEmpty()) {
            try {
                val arr = JSONArray(ctx.assets.open("alternatives.json").bufferedReader().use { it.readText() })
                val out = ArrayList<Topic>()
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    val opts = ArrayList<TopicOption>()
                    val oa = o.optJSONArray("options") ?: JSONArray()
                    for (j in 0 until oa.length()) {
                        val p = oa.getJSONObject(j)
                        opts.add(TopicOption(p.optString("repo"), p.optString("license"), p.optString("language"), p.optString("effort"), p.optString("fit"), p.optString("limit")))
                    }
                    out.add(Topic(o.optString("title"), strList(o, "brands"), strList(o, "terms"), opts))
                }
                topics = out
            } catch (e: Exception) {
                topics = emptyList()
            }
        }
        if (issues.isEmpty()) {
            try {
                val arr = JSONArray(ctx.assets.open("monthly.json").bufferedReader().use { it.readText() })
                val out = ArrayList<Issue>()
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    val pa = o.optJSONArray("projects") ?: JSONArray()
                    val list = ArrayList<IssueProject>()
                    for (j in 0 until pa.length()) {
                        val p = pa.getJSONObject(j)
                        list.add(IssueProject(p.optString("repo"), p.optString("category"), p.optString("summary")))
                    }
                    out.add(Issue(o.optInt("number"), list))
                }
                issues = out
            } catch (e: Exception) {
                issues = emptyList()
            }
        }
        loaded = true
    }

    private fun strList(o: JSONObject, key: String): List<String> {
        val a = o.optJSONArray(key) ?: return emptyList()
        val out = ArrayList<String>(a.length())
        for (i in 0 until a.length()) out.add(a.optString(i))
        return out
    }

    private fun parseApp(o: JSONObject): AppInfo {
        val downloads = HashMap<String, DlInfo>()
        val d = o.optJSONObject("downloads")
        if (d != null) {
            for (k in d.keys()) {
                val v = d.optJSONObject(k) ?: continue
                downloads[k] = DlInfo(v.optString("url"), v.optString("name"), v.optLong("size", 0), v.optBoolean("file", false))
            }
        }
        return AppInfo(
            fullName = o.optString("fullName"),
            owner = o.optString("owner"),
            name = o.optString("name"),
            title = o.optString("title").ifEmpty { o.optString("name") },
            summary = o.optString("summary").ifEmpty { o.optString("description") },
            groups = strList(o, "groups").ifEmpty { listOf("other") },
            description = o.optString("description"),
            stars = o.optLong("stars", 0),
            forks = o.optLong("forks", 0),
            license = o.optString("license"),
            language = o.optString("language"),
            topics = strList(o, "topics"),
            homepage = o.optString("homepage"),
            url = o.optString("url").ifEmpty { "https://github.com/" + o.optString("fullName") },
            pushedAt = o.optString("pushedAt"),
            version = o.optString("version"),
            icon = o.optString("icon"),
            avatar = o.optString("avatar"),
            screenshots = strList(o, "screenshots"),
            downloads = downloads,
            localIcon = o.optBoolean("localIcon", false),
        )
    }

    fun find(fullName: String): AppInfo? = index[fullName.lowercase()]?.let { apps[it] }

    fun catLabel(id: String?): String = CATS.firstOrNull { it.first == id }?.second ?: "其他应用"
    fun primaryGroup(a: AppInfo): String = a.groups.firstOrNull() ?: "other"
    fun platformLabel(id: String): String = PLATFORMS.firstOrNull { it.first == id }?.second ?: "其他"

    fun hot(n: Long): String = if (n >= 1000) String.format(Locale.US, "%.1fk", n / 1000.0) else n.toString()

    fun bytes(n: Long): String {
        if (n < 1024) return "$n B"
        val units = listOf("KB", "MB", "GB", "TB")
        var v = n / 1024.0
        var i = 0
        while (v >= 1024.0 && i < units.size - 1) {
            v /= 1024.0
            i++
        }
        return String.format(Locale.US, "%.1f %s", v, units[i])
    }

    fun dateOnly(iso: String): String = if (iso.length >= 10) iso.substring(0, 10) else iso

    fun dateCn(iso: String): String {
        val t = iso.trim()
        if (t.length < 16) return t
        try {
            val p = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US)
            p.timeZone = TimeZone.getTimeZone("UTC")
            val cut = if (t.length >= 19) t.substring(0, 19) else t.substring(0, 16).replace('T', 'T') + ":00"
            val d: Date = p.parse(cut.replace(' ', 'T')) ?: return t.substring(0, 16).replace('T', ' ')
            val out = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US)
            out.timeZone = TimeZone.getTimeZone("GMT+8")
            return out.format(d)
        } catch (e: Exception) {
            return t.substring(0, 16).replace('T', ' ')
        }
    }

    fun ago(iso: String): String {
        try {
            val p = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US)
            p.timeZone = TimeZone.getTimeZone("UTC")
            val cut = if (iso.length >= 19) iso.substring(0, 19) else return ""
            val d = p.parse(cut) ?: return ""
            val days = ((System.currentTimeMillis() - d.time) / 86400000.0).toInt()
            return when {
                days <= 0 -> "今天"
                days < 30 -> "$days 天前"
                days < 365 -> "${days / 30} 个月前"
                else -> "${days / 365} 年前"
            }
        } catch (e: Exception) {
            return ""
        }
    }

    private fun hay(a: AppInfo): String = haystacks.getOrPut(a.fullName) {
        val sb = StringBuilder(384)
        sb.append(a.title.lowercase()).append(' ').append(a.fullName.lowercase()).append(' ')
            .append(a.summary.lowercase()).append(' ').append(a.description.lowercase()).append(' ')
            .append(a.language.lowercase()).append(' ')
        for (t in a.topics) sb.append(t.lowercase()).append(' ')
        for (g in a.groups) sb.append(catLabel(g)).append(' ')
        sb.toString()
    }

    private fun score(a: AppInfo, terms: List<String>): Int? {
        if (terms.isEmpty()) return 0
        val title = a.title.lowercase()
        val full = a.fullName.lowercase()
        val summary = a.summary.lowercase()
        val desc = a.description.lowercase()
        val topics = a.topics.joinToString(" ").lowercase()
        val cats = a.groups.joinToString(" ") { catLabel(it) }
        var total = 0
        for (t in terms) {
            var s = 0
            if (title == t) s += 120 else if (title.startsWith(t)) s += 80 else if (title.contains(t)) s += 60
            if (full.contains(t)) s += 40
            if (summary.contains(t)) s += 30
            if (cats.contains(t)) s += 20
            if (topics.contains(t)) s += 16
            if (desc.contains(t)) s += 12
            if (s == 0) return null
            total += s
        }
        return total
    }

    fun search(q: String): List<AppInfo> {
        val terms = q.trim().lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (terms.isEmpty()) return emptyList()
        val hits = ArrayList<Pair<Int, AppInfo>>()
        for (a in apps) {
            val s = score(a, terms)
            if (s != null) hits.add(s to a)
        }
        if (hits.isEmpty() && terms.size == 1) {
            // 中文多字词回退：按二元组任意命中
            val t = terms[0]
            val grams = ArrayList<String>()
            var i = 0
            while (i + 1 < t.length) {
                grams.add(t.substring(i, i + 2)); i++
            }
            if (grams.isNotEmpty()) {
                for (a in apps) {
                    val h = hay(a)
                    var s = 0
                    for (g in grams) if (h.contains(g)) s += 24
                    if (s > 0) hits.add(s to a)
                }
            }
        }
        hits.sortWith(compareByDescending<Pair<Int, AppInfo>> { it.first }.thenByDescending { it.second.stars })
        return hits.map { it.second }
    }

    /** 内置本地助手：意图扩展 + 目录检索 */
    fun localAssistant(q: String): Pair<String, List<String>> {
        val exp = listOf(
            listOf("录屏", "录视频", "屏幕录制", "录制屏幕", "录教程") to listOf("screen recorder recording", "录屏"),
            listOf("截图", "截屏", "抓图") to listOf("screenshot capture", "截图"),
            listOf("笔记", "记笔记", "知识库", "记事", "备忘录") to listOf("notes markdown note", "笔记"),
            listOf("下载", "下载器", "下载工具", "多线程", "磁力", "种子") to listOf("download manager", "下载"),
            listOf("远程", "远控", "远程桌面", "远程协助", "帮人") to listOf("remote desktop", "远程"),
            listOf("播放器", "看视频", "影片", "电影", "追剧") to listOf("video player", "播放器"),
            listOf("音乐", "听歌", "歌曲", "歌") to listOf("music player", "音乐"),
            listOf("漫画", "看漫") to listOf("manga comic", "漫画"),
            listOf("电子书", "看书", "阅读", "epub", "小说", "rss") to listOf("ebook reader rss", "阅读"),
            listOf("密码", "密码管理器", "两步验证", "2fa") to listOf("password manager", "密码"),
            listOf("压缩", "解压", "7z", "压缩包") to listOf("archive compression", "压缩"),
            listOf("终端", "命令行", "shell", "terminal") to listOf("terminal shell", "终端"),
            listOf("编辑器", "文本编辑", "代码编辑", "ide", "写代码") to listOf("editor code", "编辑器"),
            listOf("ai", "聊天", "大模型", "llm", "本地模型", "ollama", "gpt") to listOf("llm local ai chat", "人工智能"),
            listOf("ai编程", "vibe", "编程助手") to listOf("coding agent ai", "人工智能"),
            listOf("代理", "vpn", "翻墙", "科学上网", "梯子", "加速器") to listOf("proxy vpn", "网络"),
            listOf("文件传输", "互传", "传文件", "局域网传输", "隔空") to listOf("file transfer sharing", "传输"),
            listOf("投屏", "手机投屏", "安卓控制") to listOf("scrcpy mirroring", "投屏"),
            listOf("同步", "网盘", "备份") to listOf("sync backup", "同步"),
            listOf("网速", "流量", "监控", "系统监视", "测温", "硬件") to listOf("monitor system", "监控"),
            listOf("壁纸", "动态壁纸", "桌面") to listOf("wallpaper", "壁纸"),
        )
        val lower = q.lowercase()
        val terms = LinkedHashSet<String>()
        for ((keys, adds) in exp) {
            if (keys.any { lower.contains(it) }) {
                for (a in adds) for (t in a.split(" ")) if (t.isNotEmpty()) terms.add(t)
            }
        }
        val stop = listOf("找一款", "找找", "帮我", "推荐", "有没有", "什么", "哪个", "软件", "工具", "应用", "的", "一款", "好用", "想", "要", "用")
        var cleaned = lower
        for (s in stop) cleaned = cleaned.replace(s, " ")
        val direct = cleaned.split(Regex("[\\s，。,.!?！？、]+")).filter { it.isNotEmpty() }.take(4)
        terms.addAll(direct)

        val scored = ArrayList<Pair<Int, AppInfo>>()
        for (a in apps) {
            var best = 0
            for (t in terms) {
                val s = score(a, listOf(t))
                if (s != null) best += s
            }
            val full = lower.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
            val fs = score(a, full)
            if (fs != null) best += fs * 2
            if (best > 0) scored.add(best to a)
        }
        scored.sortWith(compareByDescending<Pair<Int, AppInfo>> { it.first }.thenByDescending { it.second.stars })
        val top = scored.take(4).map { it.second }
        val repos = top.map { it.fullName }
        if (repos.isEmpty()) return "暂时没找到很贴合的应用。可以换个说法（例如「录屏」「下载」「笔记」「远程协助」），或者回到首页直接搜索关键词。" to repos
        val sb = StringBuilder("为你找到 ${repos.size} 款相关应用：\n")
        top.forEachIndexed { i, a -> sb.append("${i + 1}. ${a.title}（${a.summary}）\n") }
        sb.append("\n点击下面的条目查看详情并下载。")
        return sb.toString() to repos
    }

    /** 从上游同步最新目录并与内置中文标题/分类合并，保存到 filesDir/catalog.json */
    fun syncCatalog(ctx: Context): String {
        val src = "https://raw.githubusercontent.com/Setups-Works/getfoss/main/apps/web/data/catalog.json"
        val text = try {
            String(Net.get(src, 30000), Charsets.UTF_8)
        } catch (e: Exception) {
            String(Net.get(Net.mirrorUrl("https://gh-proxy.com/", src), 40000), Charsets.UTF_8)
        }
        val root = JSONObject(text)
        val fresh = root.getJSONArray("apps")
        if (fresh.length() < 50) throw RuntimeException("目录内容过少，已拒绝")
        val old = HashMap<String, AppInfo>()
        for (a in apps) old[a.fullName.lowercase()] = a
        val merged = ArrayList<AppInfo>()
        for (i in 0 until fresh.length()) {
            val a = parseApp(fresh.getJSONObject(i))
            val o = old[a.fullName.lowercase()]
            merged.add(
                if (o != null) a.copy(title = o.title, summary = o.summary, groups = o.groups, localIcon = o.localIcon) else a
            )
        }
        merged.sortByDescending { it.stars }
        val out = JSONObject()
        out.put("generatedAt", root.optString("generatedAt"))
        val arr = JSONArray()
        for (a in merged) arr.put(appToJson(a))
        out.put("apps", arr)
        File(ctx.filesDir, "catalog.json").writeText(out.toString())
        load(ctx, force = true)
        return "目录已同步 · ${merged.size} 个应用 · ${dateCn(generatedAt)}"
    }

    private fun appToJson(a: AppInfo): JSONObject {
        val o = JSONObject()
        o.put("fullName", a.fullName); o.put("owner", a.owner); o.put("name", a.name)
        o.put("title", a.title); o.put("summary", a.summary)
        o.put("groups", JSONArray(a.groups)); o.put("description", a.description)
        o.put("stars", a.stars); o.put("forks", a.forks); o.put("license", a.license); o.put("language", a.language)
        o.put("topics", JSONArray(a.topics)); o.put("homepage", a.homepage); o.put("url", a.url)
        o.put("pushedAt", a.pushedAt); o.put("version", a.version); o.put("icon", a.icon); o.put("avatar", a.avatar)
        o.put("screenshots", JSONArray(a.screenshots))
        val dl = JSONObject()
        for ((k, v) in a.downloads) {
            dl.put(k, JSONObject().put("url", v.url).put("name", v.name).put("size", v.size).put("file", v.file))
        }
        o.put("downloads", dl)
        o.put("localIcon", a.localIcon)
        return o
    }
}