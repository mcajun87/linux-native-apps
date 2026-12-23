package com.macang.client

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap

/** GitHub REST API 封装：Bearer 令牌、内存缓存、中文错误提示。 */
object Api {
    private val cache = ConcurrentHashMap<String, String>()

    fun clearCache() { cache.clear() }

    fun call(ctx: Context, method: String, path: String, body: String? = null, fresh: Boolean = false, upload: Boolean = false): String {
        val st = Store(ctx)
        val base = if (upload) st.uploadBase else st.apiBase
        val url = if (path.startsWith("http")) path else base + path
        val key = "${st.token()}|$url"
        if (method == "GET" && !fresh) cache[key]?.let { return it }
        val h = HashMap<String, String>()
        h["Accept"] = "application/vnd.github+json"
        val tok = st.token()
        if (tok.isNotBlank()) h["Authorization"] = "token $tok"
        if (body != null) h["Content-Type"] = "application/json; charset=utf-8"
        val text = try {
            Net.request(url, method, h, body, st.timeoutSec)
        } catch (e: Net.HttpError) {
            throw RuntimeException(errMsg(e))
        } catch (e: Exception) {
            throw RuntimeException("网络错误：${e.message ?: e.javaClass.simpleName}")
        }
        if (method == "GET") {
            if (cache.size > 120) cache.clear()
            cache[key] = text
        }
        return text
    }

    private fun errMsg(e: Net.HttpError): String {
        val msg = try { JSONObject(e.body).optString("message") } catch (_: Exception) { "" }
        val base = when (e.code) {
            401 -> "令牌无效或已过期（401）"
            403 -> if (msg.contains("rate limit", true)) "触发 GitHub 接口限流，请稍后再试（403）" else "没有权限执行该操作（403）"
            404 -> "未找到资源或无权访问（404）"
            422 -> "请求参数无效或已存在（422）"
            else -> "请求失败（HTTP ${e.code}）"
        }
        return base + if (msg.isNotBlank()) " · $msg" else ""
    }

    fun get(ctx: Context, path: String, fresh: Boolean = false): String = call(ctx, "GET", path, null, fresh)

    fun obj(ctx: Context, path: String, fresh: Boolean = false): JSONObject =
        try { JSONObject(get(ctx, path, fresh)) } catch (e: RuntimeException) { throw e } catch (_: Exception) { JSONObject() }

    fun arr(ctx: Context, path: String, fresh: Boolean = false): JSONArray =
        try { JSONArray(get(ctx, path, fresh)) } catch (e: RuntimeException) { throw e } catch (_: Exception) { JSONArray() }

    fun send(ctx: Context, method: String, path: String, body: JSONObject? = null): JSONObject? {
        val text = call(ctx, method, path, body?.toString())
        if (text.isBlank()) return null
        return try { JSONObject(text) } catch (_: Exception) { null }
    }
}
