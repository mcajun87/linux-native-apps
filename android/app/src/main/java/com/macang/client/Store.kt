package com.macang.client

import android.content.Context
import android.content.res.Configuration
import org.json.JSONArray
import org.json.JSONObject

data class Account(val login: String, val token: String, val name: String)

/** 本机配置：账号/令牌、主题、接口地址、最近访问。全部保存在 SharedPreferences。 */
class Store(private val ctx: Context) {
    private val prefs = ctx.getSharedPreferences("macang", Context.MODE_PRIVATE)
    @Volatile private var accountsCache: MutableList<Account>? = null

    var theme: String
        get() = prefs.getString("theme", "system") ?: "system"
        set(v) { prefs.edit().putString("theme", v).apply() }

    var dynamicColor: Boolean
        get() = prefs.getBoolean("dynamic_color", true)
        set(v) { prefs.edit().putBoolean("dynamic_color", v).apply() }

    var apiBase: String
        get() = prefs.getString("api_base", "https://api.github.com") ?: "https://api.github.com"
        set(v) { prefs.edit().putString("api_base", v.trim().trimEnd('/')).apply() }

    var uploadBase: String
        get() = prefs.getString("upload_base", "https://uploads.github.com") ?: "https://uploads.github.com"
        set(v) { prefs.edit().putString("upload_base", v.trim().trimEnd('/')).apply() }

    var timeoutSec: Int
        get() = prefs.getInt("timeout_sec", 25)
        set(v) { prefs.edit().putInt("timeout_sec", v).apply() }

    var currentLogin: String
        get() = prefs.getString("current_login", "") ?: ""
        set(v) { prefs.edit().putString("current_login", v).apply() }

    fun isDark(): Boolean = when (theme) {
        "dark" -> true
        "light" -> false
        else -> (ctx.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    }

    fun accounts(): MutableList<Account> {
        accountsCache?.let { return ArrayList(it) }
        val out = ArrayList<Account>()
        try {
            val arr = JSONArray(prefs.getString("accounts", "[]"))
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                val login = if (o.isNull("login")) "" else o.optString("login")
                val token = if (o.isNull("token")) "" else o.optString("token")
                var name = if (o.isNull("name")) "" else o.optString("name")
                // 兼容旧版本把 JSON null 误存成字符串 "null" 的账号
                if (name == "null") name = ""
                if (login.isNotBlank()) out.add(Account(login, token, name))
            }
        } catch (_: Exception) {}
        accountsCache = ArrayList(out)
        return out
    }

    private fun saveAccounts(list: List<Account>) {
        accountsCache = ArrayList(list)
        val arr = JSONArray()
        for (a in list) arr.put(JSONObject().put("login", a.login).put("token", a.token).put("name", a.name))
        prefs.edit().putString("accounts", arr.toString()).apply()
    }

    fun saveAccount(login: String, token: String, name: String) {
        val list = accounts().filter { it.login != login }.toMutableList()
        val fixedName = if (name == "null") "" else name
        list.add(0, Account(login, token.trim(), fixedName))
        saveAccounts(list)
        currentLogin = login
    }

    fun removeAccount(login: String) {
        val list = accounts().filter { it.login != login }.toMutableList()
        saveAccounts(list)
        if (currentLogin == login) currentLogin = list.firstOrNull()?.login ?: ""
    }

    fun current(): Account? = accounts().firstOrNull { it.login == currentLogin } ?: accounts().firstOrNull()

    fun token(): String = current()?.token ?: ""

    fun recent(): MutableList<String> {
        return (prefs.getString("recent", "") ?: "").split("\n").filter { it.isNotBlank() }.toMutableList()
    }

    fun addRecent(full: String) {
        val list = recent()
        list.remove(full)
        list.add(0, full)
        while (list.size > 10) list.removeAt(list.size - 1)
        prefs.edit().putString("recent", list.joinToString("\n")).apply()
    }

    fun clearRecent() { prefs.edit().remove("recent").apply() }
}
