package app.jithub.android

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.util.LruCache
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

object Net {
    const val UA = "JithubAndroid/0.5 (Linux; Android)"
    const val MIRROR = "https://gh-proxy.com/"

    private val iconCache = LruCache<String, Bitmap>(240)
    private val imgCache = LruCache<String, Bitmap>(48)

    fun isGithubUrl(url: String): Boolean =
        url.startsWith("https://github.com/") || url.startsWith("https://raw.githubusercontent.com/") || url.startsWith("https://objects.githubusercontent.com/")

    fun mirrorUrl(prefix: String, url: String): String {
        val p = prefix.trim()
        if (p.isEmpty()) return url
        return if (p.endsWith("/")) p + url else "$p/$url"
    }

    private fun open(url: String, headers: Map<String, String>, timeoutMs: Int, method: String = "GET", body: ByteArray? = null): HttpURLConnection {
        val c = URL(url).openConnection() as HttpURLConnection
        c.requestMethod = method
        c.connectTimeout = 15000
        c.readTimeout = timeoutMs
        c.instanceFollowRedirects = true
        c.setRequestProperty("User-Agent", UA)
        for ((k, v) in headers) c.setRequestProperty(k, v)
        if (body != null) {
            c.doOutput = true
            c.setRequestProperty("Content-Type", "application/json")
            c.outputStream.use { it.write(body) }
        }
        return c
    }

    fun get(url: String, timeoutMs: Int = 20000, headers: Map<String, String> = emptyMap()): ByteArray {
        var cur = url
        var redirects = 0
        while (true) {
            val c = open(cur, headers, timeoutMs)
            val code = c.responseCode
            if (code in 300..399 && redirects < 5) {
                val loc = c.getHeaderField("Location")
                c.disconnect()
                if (loc != null) {
                    cur = if (loc.startsWith("http")) loc else URL(URL(cur), loc).toString()
                    redirects++
                    continue
                }
            }
            if (code !in 200..299) {
                val err = try { c.errorStream?.bufferedReader()?.use { it.readText() } ?: "" } catch (_: Exception) { "" }
                c.disconnect()
                throw RuntimeException("HTTP $code ${err.take(120)}")
            }
            val bytes = c.inputStream.use { it.readBytes() }
            c.disconnect()
            return bytes
        }
    }

    fun getString(url: String, timeoutMs: Int = 20000, headers: Map<String, String> = emptyMap()): String =
        String(get(url, timeoutMs, headers), Charsets.UTF_8)

    fun postJson(url: String, headers: Map<String, String>, body: String, timeoutMs: Int = 60000): String {
        val c = open(url, headers, timeoutMs, "POST", body.toByteArray(Charsets.UTF_8))
        val code = c.responseCode
        val stream = if (code in 200..299) c.inputStream else c.errorStream
        val text = stream?.use { String(it.readBytes(), Charsets.UTF_8) } ?: ""
        c.disconnect()
        if (code !in 200..299) throw RuntimeException("HTTP $code ${text.take(160)}")
        return text
    }

    fun openExternal(ctx: Context, url: String) {
        try {
            ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: Exception) {}
    }

    fun openFile(ctx: Context, path: String) {
        try {
            val f = File(path)
            if (!f.exists()) return
            val uri = Uri.parse("content://app.jithub.android.files/" + Uri.encode(f.name))
            val mime = when (f.extension.lowercase()) {
                "apk" -> "application/vnd.android.package-archive"
                "zip" -> "application/zip"
                "deb" -> "application/vnd.debian.binary-package"
                "pdf" -> "application/pdf"
                "png" -> "image/png"
                "jpg", "jpeg" -> "image/jpeg"
                else -> "*/*"
            }
            val it = Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, mime)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            if (mime == "application/vnd.android.package-archive" && android.os.Build.VERSION.SDK_INT >= 26) {
                it.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            ctx.startActivity(it)
        } catch (_: Exception) {}
    }

    private fun sha1(s: String): String {
        val md = MessageDigest.getInstance("SHA-1")
        return md.digest(s.toByteArray()).joinToString("") { "%02x".format(it) }
    }

    /** 从 APK assets/icons 读取应用图标（内存缓存） */
    fun assetIcon(ctx: Context, fullName: String): Bitmap? {
        iconCache.get(fullName)?.let { return it }
        val key = fullName.replace("/", "__") + ".png"
        return try {
            val bmp = ctx.assets.open("icons/$key").use { BitmapFactory.decodeStream(it) }
            if (bmp != null) iconCache.put(fullName, bmp)
            bmp
        } catch (_: Exception) {
            null
        }
    }

    /** 远程图片：内存缓存 → 磁盘缓存 → 直连 → 镜像，依次尝试 */
    fun remoteImage(ctx: Context, url: String): Bitmap? {
        imgCache.get(url)?.let { return it }
        val dir = File(ctx.cacheDir, "img").apply { mkdirs() }
        val f = File(dir, sha1(url) + ".img")
        if (f.exists() && f.length() > 0) {
            val b = BitmapFactory.decodeFile(f.absolutePath)
            if (b != null) {
                imgCache.put(url, b)
                return b
            }
        }
        val urls = ArrayList<String>()
        urls.add(url)
        if (isGithubUrl(url)) urls.add(mirrorUrl(MIRROR, url))
        for (u in urls) {
            try {
                val bytes = get(u, 40000)
                if (bytes.isNotEmpty()) {
                    try { f.writeBytes(bytes) } catch (_: Exception) {}
                    val b = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
                    if (b != null) {
                        imgCache.put(url, b)
                        return b
                    }
                }
            } catch (_: Exception) {}
        }
        return null
    }
}

/** 简易异步图片加载到 ImageView：tag 不匹配则丢弃 */
object ImageLoader {
    fun load(view: android.widget.ImageView, url: String, placeholder: Int = 0x00000000) {
        view.tag = url
        view.setImageBitmap(null)
        view.setBackgroundColor(placeholder)
        Thread {
            val bmp = try { Net.remoteImage(view.context, url) } catch (_: Exception) { null }
            view.post {
                if (view.tag == url && bmp != null) {
                    view.setBackgroundColor(0x00000000)
                    view.setImageBitmap(bmp)
                }
            }
        }.start()
    }
}