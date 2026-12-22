package com.macang.client

import android.util.Base64
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL

/** 原生 HTTP 客户端：只用 HttpURLConnection，不依赖任何第三方网络库。 */
object Net {
    const val UA = "MacangAndroid/5.29.0 (Linux; Android native)"

    class HttpError(val code: Int, val body: String) : RuntimeException("HTTP $code ${body.take(120)}")

    fun request(
        url: String, method: String = "GET", headers: Map<String, String> = emptyMap(),
        body: String? = null, timeoutSec: Int = 25,
    ): String {
        var cur = url
        var redirects = 0
        while (true) {
            val c = URL(cur).openConnection() as HttpURLConnection
            c.requestMethod = method
            c.connectTimeout = 15000
            c.readTimeout = timeoutSec * 1000
            c.instanceFollowRedirects = true
            c.setRequestProperty("User-Agent", UA)
            for ((k, v) in headers) c.setRequestProperty(k, v)
            if (body != null) {
                c.doOutput = true
                if (c.getRequestProperty("Content-Type") == null) c.setRequestProperty("Content-Type", "application/json; charset=utf-8")
                c.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            }
            val code = c.responseCode
            if (method == "GET" && code in 300..399 && redirects < 5) {
                val loc = c.getHeaderField("Location")
                c.disconnect()
                if (loc != null) {
                    cur = if (loc.startsWith("http")) loc else URL(URL(cur), loc).toString()
                    redirects++
                    continue
                }
            }
            val stream = if (code in 200..299) c.inputStream else c.errorStream
            val text = try { stream?.use { String(it.readBytes(), Charsets.UTF_8) } ?: "" } catch (_: Exception) { "" }
            c.disconnect()
            if (code !in 200..299) throw HttpError(code, text)
            return text
        }
    }

    fun b64Decode(data: String): String {
        val clean = data.replace("\n", "").replace("\r", "")
        return try { String(Base64.decode(clean, Base64.DEFAULT), Charsets.UTF_8) } catch (_: Exception) { "" }
    }

    fun b64Encode(text: String): String = Base64.encodeToString(text.toByteArray(Charsets.UTF_8), Base64.NO_WRAP)

    fun buildQuery(map: List<Pair<String, String>>): String =
        map.joinToString("&") { (k, v) -> urlEnc(k) + "=" + urlEnc(v) }

    fun urlEnc(s: String): String = java.net.URLEncoder.encode(s, "UTF-8").replace("+", "%20")
}
