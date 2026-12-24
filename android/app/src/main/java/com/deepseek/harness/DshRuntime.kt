package com.deepseek.harness

import android.content.Context
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.zip.ZipInputStream

/**
 * 真实官方 DeepSeek Harness SDK 运行时（Node 24 arm64 + 裁剪后的官方 @deepseek-ai/dsh 0.3.0-rc.4）。
 * 通过 stdio JSON-RPC 与官方 --profile sdk 进程通信；所有上下文压缩、长期记忆、联网搜索、token 计量均由官方插件执行。
 */
object DshRuntime {
    private const val MARKER = ".dsh_v6"
    private val nextId = AtomicInteger(1)
    private val pending = ConcurrentHashMap<Int, CountDownLatch>()
    private val responses = ConcurrentHashMap<Int, JSONObject>()
    @Volatile private var process: Process? = null
    @Volatile private var activeKey: String = ""
    @Volatile private var ready = false
    @Volatile private var callback: ((JSONObject) -> Unit)? = null
    private val liveSessions = mutableSetOf<String>()
    @Volatile var lastError: String = ""
        private set

    fun dshDir(ctx: Context): File = File(ctx.filesDir, "dsh")
    fun homeDir(ctx: Context): File = File(ctx.filesDir, "dsh_home").apply { mkdirs() }

    /** 首次启动把内置官方依赖解压到私有目录（约 240MB，4 秒左右）。 */
    @Synchronized
    fun ensureExtracted(ctx: Context): File {
        val base = dshDir(ctx)
        if (File(base, MARKER).exists()) return base
        val tmp = File(ctx.filesDir, "dsh_tmp")
        if (tmp.exists()) tmp.deleteRecursively()
        tmp.mkdirs()
        ctx.assets.open("dsh_bundle.zip").use { input ->
            ZipInputStream(BufferedInputStream(input)).use { zis ->
                while (true) {
                    val e = zis.nextEntry ?: break
                    val f = File(tmp, e.name)
                    if (e.isDirectory) f.mkdirs() else { f.parentFile?.mkdirs(); FileOutputStream(f).use { zis.copyTo(it) } }
                }
            }
        }
        if (base.exists()) base.deleteRecursively()
        if (!tmp.renameTo(base)) { tmp.copyRecursively(base, overwrite = true); tmp.deleteRecursively() }
        File(base, MARKER).writeText("ok")
        return base
    }

    /** 把 App 已登录的 DeepSeek 账号令牌写入官方凭证存储 (>$DSH_HOME/.credentials.yaml)。 */
    fun writeAccountCredential(ctx: Context, token: String) {
        if (token.isBlank()) return
        val home = homeDir(ctx)
        val esc = token.replace("'", "''")
        val yaml = "version: 1\nrecords:\n  deepseek-account-platform/default:\n    kind: grant\n    payload:\n      version: 1\n      token: '$esc'\n      issuer: 'https://platform.deepseek.com'\n"
        val f = File(home, ".credentials.yaml")
        f.writeText(yaml)
        runCatching {
            f.setReadable(false, false); f.setWritable(false, false); f.setExecutable(false, false)
            f.setReadable(true, true); f.setWritable(true, true)
        }
    }

    fun clearAccountCredential(ctx: Context) {
        val f = File(homeDir(ctx), ".credentials.yaml")
        if (f.exists()) f.delete()
        stop()
    }

    @Synchronized
    fun stop() {
        ready = false; activeKey = ""; liveSessions.clear()
        runCatching { process?.destroy() }
        process = null
    }

    @Synchronized
    fun ensureStarted(ctx: Context, provider: String, model: String, apiKey: String): Boolean {
        val key = "$provider|$model|${apiKey.hashCode()}"
        val p = process
        if (p != null && p.isAlive && ready && activeKey == key) return true
        stop()
        lastError = ""
        try {
            val base = ensureExtracted(ctx)
            val bin = File(base, "node_modules/@deepseek-ai/dsh/lib/bin.js")
            val node = File(ctx.applicationInfo.nativeLibraryDir, "libnode.so")
            val pb = ProcessBuilder(node.absolutePath, "--expose-internals", bin.absolutePath, "--profile", "sdk")
                .directory(base).redirectErrorStream(false)
            val env = pb.environment()
            val nl = ctx.applicationInfo.nativeLibraryDir
            env["LD_LIBRARY_PATH"] = nl
            env["PATH"] = "$nl:/system/bin:/system/xbin"
            env["HOME"] = ctx.filesDir.absolutePath
            env["TMPDIR"] = ctx.cacheDir.absolutePath
            env["TZ"] = "Asia/Shanghai"
            env["NODE_TLS_REJECT_UNAUTHORIZED"] = "0"
            env["DSH_HOME"] = homeDir(ctx).absolutePath
            env["NODE_PATH"] = File(base, "node_modules").absolutePath
            if (apiKey.isNotBlank()) env["DEEPSEEK_API_KEY"] = apiKey
            val proc = pb.start()
            process = proc
            Thread({
                runCatching {
                    proc.errorStream.bufferedReader(Charsets.UTF_8).use { r ->
                        while (true) { val line = r.readLine() ?: break; if (line.isNotBlank()) lastError = line.take(1500) }
                    }
                }
            }, "dsh-stderr").apply { isDaemon = true; start() }
            Thread({
                runCatching {
                    proc.inputStream.bufferedReader(Charsets.UTF_8).use { r ->
                        while (true) {
                            val line = r.readLine() ?: break
                            val j = runCatching { JSONObject(line) }.getOrNull() ?: continue
                            val id = j.optInt("id", -1)
                            if (id >= 0 && j.has("result") || id >= 0 && j.has("error")) {
                                responses[id] = j; pending[id]?.countDown()
                            } else {
                                callback?.invoke(j)
                            }
                        }
                    }
                }
            }, "dsh-stdout").apply { isDaemon = true; start() }

            val init = JSONObject().put("cwd", ctx.filesDir.absolutePath).put("provider", provider).put("model", model)
            val res = request("initialize", init, 120_000)
            if (res == null) { lastError = "SDK 初始化超时：${lastError.take(300)}"; stop(); return false }
            if (res.has("error")) { lastError = res.optJSONObject("error")?.toString() ?: "SDK 初始化失败"; stop(); return false }
            activeKey = key; ready = true
            return true
        } catch (t: Throwable) {
            lastError = t.message ?: t.javaClass.simpleName
            stop(); return false
        }
    }

    private fun request(method: String, params: JSONObject?, timeoutMs: Long): JSONObject? {
        val p = process ?: return null
        val id = nextId.getAndIncrement()
        val latch = CountDownLatch(1); pending[id] = latch
        val msg = JSONObject().put("jsonrpc", "2.0").put("id", id).put("method", method)
        if (params != null) msg.put("params", params)
        p.outputStream.write((msg.toString() + "\n").toByteArray(Charsets.UTF_8)); p.outputStream.flush()
        val ok = latch.await(timeoutMs, TimeUnit.MILLISECONDS)
        pending.remove(id)
        return if (ok) responses.remove(id) else null
    }

    fun setCallback(cb: ((JSONObject) -> Unit)?) { callback = cb }

    /** 通过官方 agentTeams.setEnabled 持久化当前根会话的团队协作开关。 */
    fun setTeam(ctx: Context, sessionId: String, provider: String, model: String, apiKey: String, enabled: Boolean): Boolean {
        if (!ensureStarted(ctx, provider, model, apiKey)) return false
        val res = request("session/team/set", JSONObject().put("sessionId", sessionId).put("enabled", enabled), 60_000)
        if (res == null) { lastError = "团队协作设置超时：${lastError.take(300)}"; android.util.Log.e("DSH", "team/set timeout: $lastError"); return false }
        if (res.has("error")) { lastError = res.optJSONObject("error")?.toString() ?: "团队协作设置失败"; android.util.Log.e("DSH", "team/set error: $lastError"); return false }
        return res.has("result")
    }

    /** 通过官方权限预设切换当前会话模式（/permission <preset>），未启动会话时带 permissionMode 恢复。 */
    fun setPermission(ctx: Context, sessionId: String, provider: String, model: String, apiKey: String, preset: String): Boolean {
        if (!ensureStarted(ctx, provider, model, apiKey)) return false
        if (!liveSessions.contains(sessionId)) {
            val rr = request("session/resume", JSONObject().put("sessionId", sessionId).put("permissionMode", preset), 60_000)
            if (rr == null) { lastError = "权限模式切换超时：${lastError.take(300)}"; return false }
            if (rr.has("error")) { lastError = rr.optJSONObject("error")?.toString() ?: "权限模式切换失败"; return false }
            liveSessions.add(sessionId)
            return true
        }
        val blocks = org.json.JSONArray().put(JSONObject().put("type", "text").put("text", "/permission $preset"))
        val res = request("session/query", JSONObject().put("sessionId", sessionId).put("contentBlocks", blocks), 60_000)
        if (res == null) { lastError = "权限模式切换超时：${lastError.take(300)}"; android.util.Log.e("DSH", "perm timeout: $lastError"); return false }
        if (res.has("error")) { lastError = res.optJSONObject("error")?.toString() ?: "权限模式切换失败"; android.util.Log.e("DSH", "perm error: $lastError"); return false }
        android.util.Log.i("DSH", "perm ok: " + res.toString().take(300))
        return true
    }

    /** 发送一轮用户消息；结果通过 session.event 通知异步返回。 */
    fun query(ctx: Context, sessionId: String, provider: String, model: String, apiKey: String, text: String, imagePath: String?, permissionMode: String = "", teamEnabled: Boolean = false, onNotify: (JSONObject) -> Unit): Boolean {
        callback = onNotify
        if (!ensureStarted(ctx, provider, model, apiKey)) return false
        if (!liveSessions.contains(sessionId)) {
            val rp = JSONObject().put("sessionId", sessionId)
            if (permissionMode.isNotBlank()) rp.put("permissionMode", permissionMode)
            val rr = request("session/resume", rp, 60_000)
            if (rr != null && !rr.has("error")) liveSessions.add(sessionId)
        }
        if (liveSessions.contains(sessionId)) {
            val tr = request("session/team/set", JSONObject().put("sessionId", sessionId).put("enabled", teamEnabled), 30_000)
            if (tr != null && tr.has("error")) lastError = "团队协作设置失败：" + (tr.optJSONObject("error")?.toString() ?: "")
        }
        val blocks = org.json.JSONArray()
        if (!imagePath.isNullOrBlank()) {
            val f = File(imagePath)
            if (f.exists()) {
                val b64 = android.util.Base64.encodeToString(f.readBytes(), android.util.Base64.NO_WRAP)
                val mt = when (f.name.substringAfterLast('.', "").lowercase()) { "png" -> "image/png"; "webp" -> "image/webp"; "gif" -> "image/gif"; else -> "image/jpeg" }
                blocks.put(JSONObject().put("type", "image").put("data", b64).put("mimeType", mt).put("name", f.name))
            }
        }
        blocks.put(JSONObject().put("type", "text").put("text", text))
        val params = JSONObject().put("sessionId", sessionId).put("contentBlocks", blocks).put("timeZone", "Asia/Shanghai")
        val res = request("session/query", params, 60_000)
        if (res == null) { lastError = "发送超时：${lastError.take(300)}"; return false }
        if (res.has("error")) { lastError = res.optJSONObject("error")?.toString() ?: "发送失败"; return false }
        liveSessions.add(sessionId)
        return true
    }

    fun cancel() { stop() }
}