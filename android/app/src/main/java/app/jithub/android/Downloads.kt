package app.jithub.android

import android.content.Context
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap

data class Job(
    val id: Long, val repo: String, val title: String, val url: String, val name: String,
    val size: Long, val destDir: String, val mirror: String?, val token: String?, val tag: String,
)

/** 下载管理：后台线程下载、断点续传（Range）、暂停/继续/取消、镜像回退 */
object Downloads {
    private val tasks = ArrayList<Transfer>()
    private val ctl = ConcurrentHashMap<Long, Int>() // 1 暂停 2 取消
    private var inited = false
    @Volatile
    var onChange: (() -> Unit)? = null

    @Synchronized
    fun init(ctx: Context) {
        if (inited) return
        inited = true
        val hist = Store(ctx).history()
        for (t in hist) {
            val tt = t.copy()
            if (tt.status == "downloading" || tt.status == "queued") {
                tt.status = "paused"
                tt.message = "上次退出时已中断，可点「继续」续传"
            }
            tasks.add(tt)
        }
    }

    @Synchronized
    fun snapshot(): List<Transfer> = tasks.map { it.copy() }

    @Synchronized
    private fun find(id: Long): Transfer? = tasks.firstOrNull { it.id == id }

    @Synchronized
    private fun persist(ctx: Context) {
        Store(ctx).saveHistory(tasks)
    }

    private fun notifyChanged(ctx: Context, persistNow: Boolean = false) {
        if (persistNow) persist(ctx)
        onChange?.invoke()
    }

    fun start(ctx: Context, job: Job) {
        init(ctx)
        val dest = File(job.destDir).apply { mkdirs() }
        val part = File(dest, job.name + ".part")
        val done = if (part.exists()) part.length() else 0L
        ctl.remove(job.id)
        synchronized(this) {
            val ex = tasks.firstOrNull { it.id == job.id }
            if (ex != null) {
                ex.status = "queued"; ex.message = ""; ex.done = done; ex.url = job.url
            } else {
                tasks.add(
                    0, Transfer(
                        job.id, job.repo, job.title, job.name, job.url, job.size, done, "queued",
                        File(dest, job.name).absolutePath, "", System.currentTimeMillis() / 1000, job.tag
                    )
                )
            }
        }
        persist(ctx)
        notifyChanged(ctx)
        Thread { runJob(ctx.applicationContext, job) }.start()
    }

    fun pause(ctx: Context, id: Long) {
        ctl[id] = 1
    }

    fun cancel(ctx: Context, id: Long) {
        ctl[id] = 2
    }

    @Synchronized
    fun remove(ctx: Context, id: Long) {
        ctl.remove(id)
        tasks.removeAll { it.id == id }
        persist(ctx)
        notifyChanged(ctx)
    }

    private fun set(id: Long, f: (Transfer) -> Unit) {
        synchronized(this) {
            tasks.firstOrNull { it.id == id }?.let(f)
        }
    }

    private fun runJob(ctx: Context, job: Job) {
        val dest = File(job.destDir).apply { mkdirs() }
        val part = File(dest, job.name + ".part")
        val finalFile = File(dest, job.name)

        val urls = ArrayList<String>()
        urls.add(job.url)
        if (job.mirror != null && job.mirror.isNotBlank() && Net.isGithubUrl(job.url)) {
            urls.add(Net.mirrorUrl(job.mirror, job.url))
        }
        var lastError = "下载失败"
        for ((idx, url) in urls.withIndex()) {
            val viaMirror = idx > 0
            val sig0 = ctl.remove(job.id)
            if (sig0 == 1) {
                set(job.id) { it.status = "paused" }; notifyChanged(ctx, true); return
            }
            if (sig0 == 2) {
                part.delete(); set(job.id) { it.status = "cancelled"; it.done = 0 }; notifyChanged(ctx, true); return
            }
            set(job.id) {
                it.status = "downloading"
                it.url = url
                it.message = if (viaMirror) "镜像下载" else ""
            }
            notifyChanged(ctx)
            var conn: HttpURLConnection? = null
            try {
                val offset = if (part.exists()) part.length() else 0L
                conn = (URL(url).openConnection() as HttpURLConnection)
                conn.connectTimeout = 15000
                conn.readTimeout = 60000
                conn.instanceFollowRedirects = true
                conn.setRequestProperty("User-Agent", Net.UA)
                conn.setRequestProperty("Accept", "*/*")
                if (offset > 0) conn.setRequestProperty("Range", "bytes=$offset-")
                if (!job.token.isNullOrEmpty() && url.contains("api.github.com")) conn.setRequestProperty("Authorization", "Bearer ${job.token}")
                val code = conn.responseCode
                if (code !in 200..299) {
                    lastError = "HTTP $code"
                    conn.disconnect()
                    continue
                }
                val contentLen = conn.contentLengthLong
                val total = if (code == 206) offset + contentLen else contentLen
                if (total > 0) set(job.id) { it.size = total }
                val append = code == 206 && offset > 0
                if (!append) {
                    part.delete()
                    set(job.id) { it.done = 0 }
                }
                var done = if (append) offset else 0L
                set(job.id) { it.done = done }
                notifyChanged(ctx)
                val input = conn.inputStream
                val out = java.io.FileOutputStream(part, append)
                val buf = ByteArray(64 * 1024)
                var lastPaint = System.currentTimeMillis()
                var interrupted = false
                try {
                    while (true) {
                        val sig = ctl.remove(job.id)
                        if (sig == 1) {
                            out.flush(); out.close(); input.close(); conn.disconnect()
                            set(job.id) { it.status = "paused"; it.done = done }
                            notifyChanged(ctx, true)
                            return
                        }
                        if (sig == 2) {
                            out.close(); input.close(); conn.disconnect(); part.delete()
                            set(job.id) { it.status = "cancelled"; it.done = 0 }
                            notifyChanged(ctx, true)
                            return
                        }
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n)
                        done += n
                        val now = System.currentTimeMillis()
                        if (now - lastPaint >= 200) {
                            set(job.id) { it.done = done }
                            notifyChanged(ctx)
                            lastPaint = now
                        }
                    }
                } catch (e: Exception) {
                    lastError = "网络中断：${e.message}"
                    interrupted = true
                } finally {
                    try { out.flush(); out.close() } catch (_: Exception) {}
                    try { input.close() } catch (_: Exception) {}
                }
                try { conn.disconnect() } catch (_: Exception) {}
                set(job.id) { it.done = done }
                if (interrupted) {
                    notifyChanged(ctx, true)
                    continue
                }
                if (total > 0 && done < total) {
                    lastError = "下载不完整（$done/$total 字节）"
                    continue
                }
                // 同名文件重命名
                var target = finalFile
                if (target.exists()) {
                    val stem = target.nameWithoutExtension
                    val ext = if (target.extension.isNotEmpty()) "." + target.extension else ""
                    for (i in 1..999) {
                        val cand = File(dest, "$stem ($i)$ext")
                        if (!cand.exists()) { target = cand; break }
                    }
                }
                if (!part.renameTo(target)) {
                    lastError = "重命名失败"
                    continue
                }
                val targetPath = target.absolutePath
                set(job.id) {
                    it.status = "complete"; it.done = done; if (done > it.size) it.size = done
                    it.path = targetPath; it.message = if (viaMirror) "已完成（镜像）" else ""
                }
                notifyChanged(ctx, true)
                return
            } catch (e: Exception) {
                lastError = "连接失败：${e.message}"
                try { conn?.disconnect() } catch (_: Exception) {}
                continue
            }
        }
        set(job.id) { it.status = "failed"; it.message = lastError }
        notifyChanged(ctx, true)
    }
}