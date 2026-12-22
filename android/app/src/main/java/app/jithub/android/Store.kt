package app.jithub.android

import android.content.Context
import android.content.res.Configuration
import org.json.JSONArray
import org.json.JSONObject

data class Transfer(
    var id: Long, var repo: String, var title: String, var name: String, var url: String,
    var size: Long, var done: Long, var status: String, var path: String, var message: String,
    var created: Long, var tag: String,
)

class Store(private val ctx: Context) {
    private val prefs = ctx.getSharedPreferences("jithub", Context.MODE_PRIVATE)

    var theme: String
        get() = prefs.getString("theme", "system") ?: "system"
        set(v) { prefs.edit().putString("theme", v).apply() }
    var downloadDir: String
        get() = prefs.getString("download_dir", defaultDownloadDir()) ?: defaultDownloadDir()
        set(v) { prefs.edit().putString("download_dir", v).apply() }
    var useMirror: Boolean
        get() = prefs.getBoolean("use_mirror", false)
        set(v) { prefs.edit().putBoolean("use_mirror", v).apply() }
    var mirrorPrefix: String
        get() = prefs.getString("mirror_prefix", "https://gh-proxy.com/") ?: "https://gh-proxy.com/"
        set(v) { prefs.edit().putString("mirror_prefix", v).apply() }
    var ghToken: String
        get() = prefs.getString("gh_token", "") ?: ""
        set(v) { prefs.edit().putString("gh_token", v).apply() }
    var aiBase: String
        get() = prefs.getString("ai_base", "https://api.openai.com/v1") ?: "https://api.openai.com/v1"
        set(v) { prefs.edit().putString("ai_base", v).apply() }
    var aiKey: String
        get() = prefs.getString("ai_key", "") ?: ""
        set(v) { prefs.edit().putString("ai_key", v).apply() }
    var aiModel: String
        get() = prefs.getString("ai_model", "gpt-4o-mini") ?: "gpt-4o-mini"
        set(v) { prefs.edit().putString("ai_model", v).apply() }

    fun defaultDownloadDir(): String {
        val ext = ctx.getExternalFilesDir(android.os.Environment.DIRECTORY_DOWNLOADS)
        return (ext ?: ctx.filesDir).absolutePath + "/Jithub"
    }

    fun isDark(): Boolean = when (theme) {
        "dark" -> true
        "light" -> false
        else -> (ctx.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    }

    // ---------- 收藏 ----------
    fun favorites(): List<String> {
        val s = prefs.getStringSet("favorites", emptySet()) ?: emptySet()
        return s.toList()
    }
    fun isFavorite(full: String): Boolean = favorites().any { it.equals(full, ignoreCase = true) }
    fun toggleFavorite(full: String): Boolean {
        val cur = favorites().toMutableList()
        val exists = cur.any { it.equals(full, ignoreCase = true) }
        if (exists) cur.removeAll { it.equals(full, ignoreCase = true) } else cur.add(full)
        prefs.edit().putStringSet("favorites", cur.toSet()).apply()
        return !exists
    }

    // ---------- 下载记录 ----------
    fun history(): MutableList<Transfer> {
        val out = ArrayList<Transfer>()
        try {
            val arr = JSONArray(prefs.getString("history", "[]"))
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                out.add(
                    Transfer(
                        o.optLong("id"), o.optString("repo"), o.optString("title"), o.optString("name"), o.optString("url"),
                        o.optLong("size"), o.optLong("done"), o.optString("status"), o.optString("path"),
                        o.optString("message"), o.optLong("created"), o.optString("tag"),
                    )
                )
            }
        } catch (_: Exception) {}
        return out
    }

    fun saveHistory(list: List<Transfer>) {
        val arr = JSONArray()
        for (t in list) {
            arr.put(
                JSONObject().put("id", t.id).put("repo", t.repo).put("title", t.title).put("name", t.name)
                    .put("url", t.url).put("size", t.size).put("done", t.done).put("status", t.status)
                    .put("path", t.path).put("message", t.message).put("created", t.created).put("tag", t.tag)
            )
        }
        prefs.edit().putString("history", arr.toString()).apply()
    }

    fun nextId(): Long {
        val v = prefs.getLong("next_id", 1L)
        prefs.edit().putLong("next_id", v + 1).apply()
        return v
    }
}