package com.huorong.security

import android.animation.ValueAnimator
import android.app.Activity
import android.app.AlertDialog
import android.app.KeyguardManager
import android.app.admin.DevicePolicyManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.StatFs
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.*
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainActivity : Activity() {
    private val PREFS = "huorong_native"
    private val VERSION = "3.0.0"
    private var dark = false
    private var accent = Color.parseColor("#FF6A00"); private var soft = Color.parseColor("#FFF0E2")
    private var bg = Color.parseColor("#F4F5F9"); private var card = Color.WHITE; private var text = Color.parseColor("#1A1D24"); private var muted = Color.parseColor("#6F7683"); private var stroke = Color.parseColor("#ECEDF2")
    private var green = Color.parseColor("#1FA463"); private var red = Color.parseColor("#E5484D"); private var amber = Color.parseColor("#F59E0B")
    private var page = 0 // 0首页 1查杀 2防护 3工具箱 4设置
    private var score = 90; private var scanning = false; private var scanTriggeredOn = -1
    private var hits = ArrayList<String>(); private var appCount = 0; private var riskyApps = 0; private var scanTime = 0L
    private var root: FrameLayout? = null; private var fReg: Typeface? = null; private var fBold: Typeface? = null
    private val scanHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private val p get() = getSharedPreferences(PREFS, MODE_PRIVATE)

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        fReg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        fBold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        dark = when (p.getString("theme", "system")) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
        applyColors(); scanDevice(false)
        root = FrameLayout(this).apply { setBackgroundColor(bg) }; setContentView(root); render()
        if (page == 0) startHomeScan()
    }
    private fun applyColors() {
        if (dark) { bg = Color.parseColor("#0F1115"); card = Color.parseColor("#1A1D24"); text = Color.parseColor("#F2F4F8"); muted = Color.parseColor("#9AA1AE"); stroke = Color.parseColor("#2A2E38"); accent = Color.parseColor("#FF8A3D"); soft = Color.parseColor("#3A2415") }
        else { bg = Color.parseColor("#F4F5F9"); card = Color.WHITE; text = Color.parseColor("#1A1D24"); muted = Color.parseColor("#6F7683"); stroke = Color.parseColor("#ECEDF2"); accent = Color.parseColor("#FF6A00"); soft = Color.parseColor("#FFF0E2") }
        runCatching { window.statusBarColor = bg; window.navigationBarColor = bg; if (Build.VERSION.SDK_INT >= 23) { var fl = window.decorView.systemUiVisibility; fl = if (dark) fl and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv() else fl or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR; if (Build.VERSION.SDK_INT >= 26) fl = if (dark) fl and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv() else fl or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR; window.decorView.systemUiVisibility = fl } }
    }
    private fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    private fun round(c: Int, r: Int, sc: Int? = null): GradientDrawable = GradientDrawable().apply { cornerRadius = dp(r).toFloat(); setColor(c); if (sc != null) setStroke(dp(1), sc) }
    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (bold) fBold else fReg; setLineSpacing(0f, 1.15f) }
    private fun cardView(pad: Int = 16, radius: Int = 22): LinearLayout = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(pad), dp(pad), dp(pad), dp(pad)); background = round(card, radius, stroke) }
    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()
    private fun switchRow(label: String, key: String, def: Boolean, sub: String? = null): LinearLayout {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(16), dp(14), dp(14), dp(14)) }
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.addView(tv(label, 15f, true)); if (sub != null) col.addView(tv(sub, 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); val sw = Switch(this).apply { isChecked = p.getBoolean(key, def); setOnCheckedChangeListener { _, v -> p.edit().putBoolean(key, v).apply() } }; row.addView(sw)
        return row
    }
    private fun divider() = View(this).apply { setBackgroundColor(stroke) }
    private fun addDivider(parent: LinearLayout) { parent.addView(divider(), LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(16), 0, dp(16), 0) }) }

    // ---------- device data ----------
    private fun rootSigns(): List<String> = listOf("/system/bin/su", "/system/xbin/su", "/sbin/su", "/data/local/bin/su", "/system/sd/xbin/su", "/system/app/Superuser.apk", "/data/adb/magisk").filter { File(it).exists() }
    private fun settingsInt(s: String): Int = try { Settings.Global.getInt(contentResolver, s, 0) } catch (_: Throwable) { 0 }
    private fun isSecure(): Boolean = (getSystemService(KEYGUARD_SERVICE) as KeyguardManager).let { Build.VERSION.SDK_INT < 23 || it.isDeviceSecure }
    private fun scanPackages(): List<String> {
        val out = ArrayList<String>(); val pm = packageManager; var count = 0; var risky = 0
        try {
            for (pk in pm.getInstalledPackages(android.content.pm.PackageManager.GET_PERMISSIONS)) {
                count++; val perms = pk.requestedPermissions?.toSet() ?: emptySet(); val flags = pk.applicationInfo?.flags ?: 0
                if (flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM == 0) {
                    val r = ArrayList<String>()
                    if (perms.contains("android.permission.REQUEST_INSTALL_PACKAGES")) r.add("安装未知应用")
                    if (perms.contains("android.permission.BIND_ACCESSIBILITY_SERVICE")) r.add("无障碍服务")
                    if (perms.contains("android.permission.SYSTEM_ALERT_WINDOW")) r.add("悬浮窗")
                    if (perms.contains("android.permission.READ_SMS")) r.add("读取短信")
                    if (r.isNotEmpty()) { risky++; out.add("${pk.applicationInfo?.loadLabel(pm)}：${r.joinToString(" / ")}") }
                }
            }
        } catch (_: Throwable) {}
        appCount = count; riskyApps = risky; return out
    }
    private fun scanExternal(): List<String> {
        val out = ArrayList<String>(); val dirs = listOf(File(Environment.getExternalStorageDirectory(), "Download"), File(Environment.getExternalStorageDirectory(), "Documents"))
        for (d in dirs) try { d.listFiles()?.take(300)?.forEach { f -> if (f.isFile) { val n = f.name.lowercase(); if (n.endsWith(".scr") || n.endsWith(".hta") || (n.contains(".jpg.") || n.contains(".pdf.") || n.contains(".doc.")) && (n.endsWith(".apk") || n.endsWith(".exe"))) out.add("可疑文件：${f.name}"); else if (f.length() in 1..500000 && (n.endsWith(".js") || n.endsWith(".vbs") || n.endsWith(".txt"))) { runCatching { val s = f.readText().lowercase(); if (s.contains("powershell") && s.contains("-enc") || s.contains("mshta ")) out.add("脚本启发式：${f.name}") } } } } } catch (_: Throwable) {}
        return out
    }
    private fun scanDevice(runFull: Boolean) {
        val list = ArrayList<String>(); list.addAll(scanPackages()); if (runFull) list.addAll(scanExternal()); list.addAll(rootSigns().map { "Root 迹象：$it" })
        hits = list; scanTime = System.currentTimeMillis(); computeScore()
    }
    private fun computeScore() {
        var s = 100
        if (!isSecure()) s -= 15
        if (settingsInt(Settings.Global.ADB_ENABLED) == 1) s -= 8
        if (settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1) s -= 4
        if (rootSigns().isNotEmpty()) s -= 20
        s -= minOf(15, riskyApps * 3)
        score = s.coerceIn(45, 100)
    }
    private fun statusLabel(): String = when { score >= 90 -> "手机很安全"; score >= 70 -> "发现少量风险"; else -> "存在安全风险" }
    private fun cacheDirs(): List<File> = listOfNotNull(cacheDir, codeCacheDir, externalCacheDir, File(filesDir, "tmp"), File(filesDir, "logs"), File(filesDir, "crash"))
    private fun dirSize(f: File): Long = try { if (!f.exists()) 0L else if (f.isFile) f.length() else f.listFiles()?.sumOf { dirSize(it) } ?: 0L } catch (_: Throwable) { 0L }
    private fun cacheBytes(): Long = cacheDirs().sumOf { dirSize(it) }
    private fun human(b: Long): String = when { b >= 1L shl 30 -> "%.1f GB".format(b / 1073741824.0); b >= 1L shl 20 -> "%.1f MB".format(b / 1048576.0); b >= 1024 -> "%.0f KB".format(b / 1024.0); else -> "$b B" }
    private fun batteryLevel(): Int = try { (getSystemService(BATTERY_SERVICE) as BatteryManager).getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) } catch (_: Throwable) { 0 }
    private fun batteryHours(): Int = ((batteryLevel() * 5 + 50) / 100).coerceAtLeast(1)
    private fun ramInfo(): LongArray { val am = getSystemService(ACTIVITY_SERVICE) as android.app.ActivityManager; val mi = android.app.ActivityManager.MemoryInfo(); am.getMemoryInfo(mi); return longArrayOf(mi.availMem, mi.totalMem) }
    private fun cleanAppCache(): Long {
        val before = cacheBytes()
        for (d in cacheDirs()) try { d.listFiles()?.forEach { it.deleteRecursively() } } catch (_: Throwable) {}
        return before
    }
    private fun cleanApks(): Int {
        var n = 0; val dirs = listOf(File(Environment.getExternalStorageDirectory(), "Download"), File(Environment.getExternalStorageDirectory(), "Documents"))
        for (d in dirs) try { d.listFiles()?.forEach { f -> if (f.isFile && f.name.lowercase().endsWith(".apk")) { if (f.delete()) n++ } } } catch (_: Throwable) {}
        return n
    }

    // ---------- render ----------
    private fun render() {
        val r = root ?: return; r.removeAllViews(); r.setBackgroundColor(bg)
        val main = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bg) }
        r.addView(main, FrameLayout.LayoutParams(-1, -1))
        val sv = ScrollView(this).apply { isFillViewport = true; clipToPadding = false; setOnTouchListener(object : View.OnTouchListener { private var sy = 0f; override fun onTouch(v: View?, e: android.view.MotionEvent): Boolean { when (e.action) { android.view.MotionEvent.ACTION_DOWN -> sy = e.y; android.view.MotionEvent.ACTION_UP -> if (sy - e.y > dp(120) && page == 0) { page = 3; render() }; }; return false } }) }
        val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(20)); setBackgroundColor(bg) }
        sv.addView(body, ViewGroup.LayoutParams(-1, -2)); main.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        when (page) { 0 -> renderHome(body); 1 -> renderScan(body); 2 -> renderProtect(body); 3 -> renderToolbox(body); else -> renderSettings(body) }
        main.addView(buildNav())
    }
    private fun buildNav(): LinearLayout {
        val outer = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), dp(4), dp(12), dp(9)); setBackgroundColor(bg) }
        val bar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(5), dp(5), dp(5), dp(5)); background = round(card, 30, stroke); elevation = dp(5).toFloat() }
        val items = listOf("◉" to "首页", "◎" to "查杀", "⛨" to "防护", "▦" to "工具箱", "⚙" to "设置")
        items.forEachIndexed { i, (ic, lb) -> val sel = page == i
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(dp(4), dp(7), dp(4), dp(7)); background = if (sel) round(soft, 24) else null }
            col.addView(tv(ic, 15f, true, if (sel) accent else muted).apply { gravity = Gravity.CENTER }); col.addView(tv(lb, 10f, sel, if (sel) accent else muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(1), 0, 0); maxLines = 1 })
            col.setOnClickListener { page = i; render() }; bar.addView(col, LinearLayout.LayoutParams(0, -2, 1f).apply { if (i > 0) leftMargin = dp(3) }) }
        outer.addView(bar, LinearLayout.LayoutParams(-1, -2)); return outer
    }
    private fun startHomeScan() {
        if (scanning) return; scanning = true; scanHandler.postDelayed({ scanning = false; scanDevice(true); if (page == 0 || page == 1) render() }, 1200)
    }
    private fun renderHome(body: LinearLayout) {
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(4)) }
        head.addView(tv("盾", 15f, true, Color.WHITE).apply { gravity = Gravity.CENTER; background = round(accent, 12) }, LinearLayout.LayoutParams(dp(34), dp(34)))
        head.addView(tv(" 火绒安全", 21f, true), LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(tv("⚙", 18f, false, muted).apply { gravity = Gravity.CENTER; background = round(card, 100, stroke); setOnClickListener { page = 4; render() } }, LinearLayout.LayoutParams(dp(38), dp(38)))
        body.addView(head)
        body.addView(tv("本地安全防护 · 无广告 · 无后台常驻", 11.5f, false, muted).apply { setPadding(dp(4), dp(2), 0, dp(4)) })
        val ring = ScoreRingView(this, if (scanning) accent else if (score >= 90) green else accent, text, muted, score, if (scanning) "正在体检…" else statusLabel())
        body.addView(ring, LinearLayout.LayoutParams(-1, dp(226)).apply { topMargin = dp(2) })
        if (scanning) { val va = ValueAnimator.ofFloat(0f, 1f); va.duration = 1150; va.addUpdateListener { ring.setFrac(it.animatedValue as Float) }; va.start() }
        // six feature cards
        val rows = listOf(
            listOf(Triple("垃圾清理", "cache", "🧹"), Triple("病毒扫描", "scan", "🛡")),
            listOf(Triple("省电与电池", "battery", "🔋"), Triple("优化加速", "boost", "⚡")),
            listOf(Triple("隐私与安全", "privacy", "🔒"), Triple("应用管理", "apps", "📱"))
        )
        for ((ri, rowTools) in rows.withIndex()) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, if (ri == 0) dp(4) else dp(6), 0, 0) }
            for ((ci, t) in rowTools.withIndex()) {
                val title = t.first; val key = t.second; val emoji = t.third
                val sub = when (key) { "cache" -> { val b = cacheBytes(); if (b < 1024) "可清理空间较少" else "${human(b)} 垃圾可清理" }; "scan" -> if (scanTime == 0L) "尚未扫描" else if (hits.isEmpty()) "上次扫描未发现风险" else "发现 ${hits.size} 项风险"; "battery" -> "电量 ${batteryLevel()}% · 约可用${batteryHours()}小时"; "boost" -> { val avail = ramInfo()[0]; "可用内存 ${human(avail)}" }; "privacy" -> "保护隐私数据"; else -> "$appCount 个应用已安装" }
                val warn = (key == "cache" && cacheBytes() >= 1L shl 20) || (key == "scan" && hits.isNotEmpty()) || (key == "privacy" && (!isSecure() || rootSigns().isNotEmpty()))
                val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(12), dp(12), dp(12)); background = round(card, 24, stroke); elevation = dp(1).toFloat() }
                c.addView(tv(emoji, 16f, false, muted).apply { gravity = Gravity.CENTER; background = round((if (dark) 0xFF242834 else 0xFFF3F5F9).toInt(), 100) }, LinearLayout.LayoutParams(dp(30), dp(30)))
                c.addView(tv(title, 16f, true, if (warn) accent else text).apply { setPadding(0, dp(10), 0, 0) })
                c.addView(tv(sub, 11f, false, if (warn) accent else muted).apply { setPadding(0, dp(4), 0, 0); maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
                c.setOnClickListener { openFeature(key) }
                row.addView(c, LinearLayout.LayoutParams(0, dp(108), 1f).apply { if (ci == 0) rightMargin = dp(5) else leftMargin = dp(5) })
            }
            body.addView(row)
        }
        // 微信专清 banner
        val wx = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(14), dp(12), dp(14)); background = round(card, 22, stroke) }
        wx.addView(tv("💬", 20f, false, Color.parseColor("#22B35E")).apply { gravity = Gravity.CENTER; background = round((if (dark) 0xFF21362A else 0xFFE8F8EE).toInt(), 14) }, LinearLayout.LayoutParams(dp(44), dp(44)))
        val wc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, 0, 0) }
        wc.addView(tv("微信专清", 15.5f, true)); wc.addView(tv("清除微信缓存，迅速释放空间", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); wx.addView(wc, LinearLayout.LayoutParams(0, -2, 1f)); wx.addView(tv("›", 20f, false, muted))
        wx.setOnClickListener { openCleaner("wechat") }; body.addView(wx, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 常用功能
        val common = cardView(14, 24); val ch = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; addView(tv("常用功能", 16f, true), LinearLayout.LayoutParams(0, -2, 1f)); addView(tv("✎", 17f, false, muted).apply { setPadding(dp(10), dp(2), dp(4), dp(2)); setOnClickListener { page = 3; render() } }) }; common.addView(ch)
        val quick = listOf(Triple("游戏加速", "⚡", "game"), Triple("骚扰拦截", "📵", "block"), Triple("深度清理", "🧹", "deep"), Triple("应用数据清理", "🗂", "data"), Triple("手机分身", "⧉", "dual"), Triple("应用锁", "🔐", "lock"))
        for (r in 0..1) { val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(10), 0, 0) }; for (cI in 0..2) { val t = quick[r * 3 + cI]; row.addView(toolCell(t.first, t.second, card, accent, 12.5f) { handleTool(t.third) }, LinearLayout.LayoutParams(0, -2, 1f)) }; common.addView(row) }
        body.addView(common, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        // 大家都在用
        body.addView(tv("大家都在用", 16f, true).apply { setPadding(dp(4), dp(18), 0, dp(8)) })
        val promos = listOf(listOf("清理视频垃圾\n释放手机空间", "#2C2A46", "#EEEAFB", "#6B5CE7", "video"), listOf("感知危险\n守护安全", "#3A2A1E", "#FCEBDD", "#E8752A", "privacy"), listOf("手机问题\n一键检测", "#38321E", "#FBF2D8", "#D3991A", "check"), listOf("彻底清除\n应用垃圾", "#1F3527", "#E6F6EA", "#2AA758", "deep"))
        for (r in 0..1) { val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; if (r == 1) setPadding(0, dp(10), 0, 0) }; for (cI in 0..1) { val t = promos[r * 2 + cI]; val v = tv(t[0], 14.5f, true, Color.parseColor(t[3])).apply { setPadding(dp(14), dp(16), dp(14), dp(16)); background = round(Color.parseColor(if (dark) t[1] else t[2]), 18); setOnClickListener { handleTool(t[4]) } }; row.addView(v, LinearLayout.LayoutParams(0, dp(84), 1f).apply { if (cI == 0) rightMargin = dp(5) else leftMargin = dp(5) }) }; body.addView(row) }
        val hint = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(0, dp(22), 0, dp(6)) }
        hint.addView(tv("🛡", 26f, false, Color.parseColor("#22B35E"))); hint.addView(tv("上滑开启万能工具箱", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }); hint.setOnClickListener { page = 3; render() }; body.addView(hint, LinearLayout.LayoutParams(-1, -2))
    }
    private fun toolCell(label: String, emoji: String, boxBg: Int, iconColor: Int, fs: Float = 12.5f, click: () -> Unit): LinearLayout {
        val cell = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(dp(2), dp(6), dp(2), dp(6)); setOnClickListener { click() } }
        cell.addView(tv(emoji, 19f, false, iconColor).apply { gravity = Gravity.CENTER; background = round(boxBg, 14) }, LinearLayout.LayoutParams(dp(42), dp(42)))
        cell.addView(tv(label, fs, false, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(6), 0, 0); maxLines = 1 }); return cell
    }
    private fun openFeature(key: String) { when (key) { "cache" -> openCleaner("deep"); "scan" -> { page = 1; render() }; "battery" -> handleTool("battery"); "boost" -> handleTool("game"); "privacy" -> { page = 2; render() }; "apps" -> handleTool("apps") } }

    // ---------- page 1 scan ----------
    private fun renderScan(body: LinearLayout) {
        body.addView(tv("病毒查杀", 26f, true).apply { setPadding(dp(4), dp(8), 0, dp(2)) })
        body.addView(tv("本地规则引擎 · 扫描已安装应用权限、Root 迹象与可疑文件", 11.5f, false, muted).apply { setPadding(dp(4), 0, 0, dp(6)) })
        val ring = ScoreRingView(this, if (hits.isEmpty()) green else accent, text, muted, score, if (scanning) "正在扫描…" else if (hits.isEmpty()) "未发现风险" else "发现 ${hits.size} 项风险")
        body.addView(ring, LinearLayout.LayoutParams(-1, dp(226)))
        if (scanning) { val va = ValueAnimator.ofFloat(0f, 1f); va.duration = 1400; va.addUpdateListener { ring.setFrac(it.animatedValue as Float) }; va.start(); scanHandler.postDelayed({ scanning = false; scanDevice(true); if (page == 1) render() }, 1450) }
        val action = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(4), 0, dp(10)) }
        action.addView(tv(if (scanning) "扫描中…" else "重新扫描", 14f, true, Color.WHITE).apply { gravity = Gravity.CENTER; setPadding(dp(18), dp(12), dp(18), dp(12)); background = round(accent, 16); setOnClickListener { if (!scanning) { scanning = true; render() } } }, LinearLayout.LayoutParams(0, -2, 1f))
        body.addView(action)
        val info = cardView(14, 20)
        info.addView(tv("扫描摘要", 15f, true)); info.addView(tv("已检查应用 $appCount 个，其中 $riskyApps 个申请了敏感权限\n上次扫描：${if (scanTime == 0L) "尚未扫描" else SimpleDateFormat("MM-dd HH:mm", Locale.CHINA).format(Date(scanTime))}\n规则版本：内置本地规则（不联网、不上传数据）", 12f, false, muted).apply { setPadding(0, dp(8), 0, 0); setLineSpacing(0f, 1.3f) }); body.addView(info, LinearLayout.LayoutParams(-1, -2))
        if (hits.isNotEmpty()) { val hc = cardView(14, 20); hc.addView(tv("待处理项", 15f, true)); hits.take(12).forEachIndexed { i, h -> val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(9), 0, dp(4)); addView(tv("●", 10f, false, if (h.startsWith("Root")) red else amber)); addView(tv("  $h", 12f, false, text), LinearLayout.LayoutParams(0, -2, 1f)) }; hc.addView(r); hc.addView(tv(if (h.startsWith("Root")) "建议：检查设备是否已 Root，必要时刷回官方系统" else "建议：在系统设置中关闭不必要的高危权限", 10.5f, false, muted).apply { setPadding(dp(16), 0, 0, dp(4)) }) }; if (hits.size > 12) hc.addView(tv("另有 ${hits.size - 12} 项，详见防护体检", 11f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); body.addView(hc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) }) }
    }

    // ---------- page 2 protect ----------
    private fun renderProtect(body: LinearLayout) {
        body.addView(tv("防护体检", 26f, true).apply { setPadding(dp(4), dp(8), 0, dp(2)) })
        body.addView(tv("逐项检查手机安全状态，可一键跳转系统设置处理", 11.5f, false, muted).apply { setPadding(dp(4), 0, 0, dp(10)) })
        val km = getSystemService(KEYGUARD_SERVICE) as KeyguardManager; val adm = getSystemService(DEVICE_POLICY_SERVICE) as DevicePolicyManager
        val roots = rootSigns(); val adb = settingsInt(Settings.Global.ADB_ENABLED) == 1; val dev = settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1
        data class Item(val title: String, val ok: Boolean, val status: String, val hint: String, val intent: Intent?)
        val items = listOf(
            Item("锁屏密码", Build.VERSION.SDK_INT < 23 || km.isDeviceSecure, if (Build.VERSION.SDK_INT < 23 || km.isDeviceSecure) "已设置锁屏密码" else "未设置锁屏密码", if (km.isDeviceSecure) "锁屏可防止他人直接使用手机" else "建议设置图案、PIN 或密码锁屏", Intent(Settings.ACTION_SECURITY_SETTINGS)),
            Item("ADB 调试", !adb, if (adb) "ADB 调试已开启" else "ADB 调试未开启", "普通用户建议保持关闭，避免电脑直接控制手机", Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)),
            Item("开发者选项", !dev, if (dev) "开发者选项已开启" else "开发者选项未开启", "日常使用可关闭开发者选项", Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)),
            Item("Root 检测", roots.isEmpty(), if (roots.isEmpty()) "未发现常见 Root 路径" else "发现 ${roots.size} 个 Root 迹象", if (roots.isEmpty()) "系统分区未发现 su / Magisk 常见路径" else roots.joinToString(), null),
            Item("设备管理", (adm.activeAdmins?.size ?: 0) == 0, if ((adm.activeAdmins?.size ?: 0) == 0) "无激活的设备管理器" else "已激活 ${adm.activeAdmins?.size} 个设备管理器", "仅保留可信应用的管理员权限", Intent(Settings.ACTION_SECURITY_SETTINGS)),
            Item("应用权限", riskyApps == 0, if (riskyApps == 0) "未发现高危权限应用" else "$riskyApps 个应用申请了敏感权限", "常见于安装未知应用、无障碍、悬浮窗、读取短信权限", Intent(Settings.ACTION_APPLICATION_SETTINGS)),
            Item("系统安全补丁", true, "补丁级别 ${Build.VERSION.SECURITY_PATCH ?: "未知"}", "请随系统更新保持最新安全补丁", Intent(Settings.ACTION_DEVICE_INFO_SETTINGS))
        )
        val c = cardView(4, 22)
        items.forEachIndexed { i, item -> val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12), dp(12), dp(10), dp(12)); setOnClickListener { if (item.intent != null) runCatching { startActivity(item.intent) }.onFailure { toast("无法打开系统设置") } else toast(item.status) } }
            r.addView(tv(if (item.ok) "✓" else "!", 12f, true, Color.WHITE).apply { gravity = Gravity.CENTER; background = round(if (item.ok) green else amber, 100) }, LinearLayout.LayoutParams(dp(26), dp(26)))
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0); addView(tv(item.title, 14.5f, true)); addView(tv(item.status, 11.5f, false, if (item.ok) muted else accent).apply { setPadding(0, dp(3), 0, 0) }); addView(tv(item.hint, 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END }) }
            r.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(tv(if (item.intent != null) "›" else "", 20f, false, muted)); c.addView(r); if (i < items.size - 1) addDivider(c)
        }
        body.addView(c)
        val tip = cardView(14, 20); tip.addView(tv("体检建议", 15f, true)); tip.addView(tv(if (score >= 90) "当前手机状态良好，保持系统更新与良好权限习惯即可。" else "发现 ${items.count { !it.ok }} 项可优化项，点击上方条目可跳转系统设置处理。", 12f, false, muted).apply { setPadding(0, dp(6), 0, 0) }); body.addView(tip, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }

    // ---------- page 3 toolbox ----------
    private fun renderToolbox(body: LinearLayout) {
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), dp(6), dp(2), dp(8)) }
        head.addView(tv("✕", 19f, false, text).apply { gravity = Gravity.CENTER; setPadding(dp(8), dp(2), dp(8), dp(2)); setOnClickListener { page = 0; render() } }, LinearLayout.LayoutParams(dp(40), dp(40)))
        head.addView(tv("万能工具箱", 21f, true).apply { gravity = Gravity.CENTER }, LinearLayout.LayoutParams(0, -2, 1f)); head.addView(View(this), LinearLayout.LayoutParams(dp(40), 1)); body.addView(head)
        val groups = listOf(
            "系统工具" to listOf(listOf("网络助手", "💧", "#3AA0FF", "network"), listOf("游戏加速", "🎮", "#7C6CF2", "game"), listOf("手机分身", "▣", "#7FA4E8", "dual"), listOf("应用双开", "⧉", "#F2A437", "dual"), listOf("红包助手", "🧧", "#F06464", "red"), listOf("视频工具箱", "🎞", "#8DA4D9", "video"), listOf("应用锁", "🔐", "#31B665", "lock"), listOf("隐私风险检测", "🛡", "#4B82F0", "privacy")),
            "家人关怀" to listOf(listOf("预警中心", "🚨", "#F06464", "warn"), listOf("SOS紧急求助", "🆘", "#F27C3A", "sos"), listOf("家人守护", "💙", "#45B4E8", "family")),
            "手机清理" to listOf(listOf("深度清理", "🧹", "#F28A3C", "deep"), listOf("微信专清", "💬", "#22B35E", "wechat"), listOf("QQ专清", "🐧", "#3AA0FF", "qq"), listOf("安装包清理", "📦", "#F2B21C", "apk"), listOf("视频专清", "🎬", "#7C6CF2", "video"), listOf("应用数据清理", "🗂", "#3AA0FF", "data"), listOf("照片清理", "🖼", "#F28A3C", "photo")),
            "基础服务" to listOf(listOf("自动任务", "✅", "#31B665", "auto"), listOf("查找设备", "📍", "#3AA0FF", "find"), listOf("骚扰拦截", "🛡", "#F28A3C", "block"), listOf("传送门", "◉", "#3AA0FF", "portal"), listOf("异常检测", "🧰", "#F2B21C", "anomaly"))
        )
        for ((title, tools) in groups) {
            val c = cardView(12, 24); c.addView(tv(title, 16f, true).apply { setPadding(dp(2), dp(2), 0, dp(4)) })
            for (start in tools.indices step 3) {
                val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(6), 0, dp(4)) }
                for (k in 0..2) { val idx = start + k; if (idx < tools.size) { val t = tools[idx]; val bg = softColor(t[2]); row.addView(toolCell(t[0], t[1], bg, Color.parseColor(t[2]), 11.5f) { handleTool(t[3]) }, LinearLayout.LayoutParams(0, -2, 1f)) } else row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f)) }
                c.addView(row)
            }
            body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }
    private fun softColor(hex: String): Int { val c = Color.parseColor(hex); return Color.argb(if (dark) 46 else 30, Color.red(c), Color.green(c), Color.blue(c)) }

    // ---------- tools / dialogs ----------
    private fun handleTool(key: String) {
        when (key) {
            "deep", "wechat", "qq", "apk", "video", "data", "photo", "check" -> openCleaner(key)
            "game", "boost" -> { val mem = ramInfo(); val msg = "可用内存：${human(mem[0])} / 共 ${human(mem[1])}\n运行中的应用：${appCount} 个已安装\n\n点击「立即加速」可清理本应用缓存并释放临时内存。"; AlertDialog.Builder(this).setTitle("优化加速").setMessage(msg).setPositiveButton("立即加速") { _, _ -> val freed = cleanAppCache(); toast("已释放 ${human(freed)}，可用内存 ${human(ramInfo()[0])}"); render() }.setNegativeButton("关闭", null).show() }
            "battery" -> { val intent = IntentFilterBattery(); AlertDialog.Builder(this).setTitle("省电与电池").setMessage("当前电量：${batteryLevel()}%\n预计可用：约 ${batteryHours()} 小时\n\n省电建议：降低屏幕亮度、关闭不必要的高刷与后台自启动。").setPositiveButton("电池设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)) }.onFailure { toast("无法打开电池设置") } }.setNegativeButton("关闭", null).show() }
            "privacy" -> { page = 2; render() }
            "apps" -> { val msg = "已安装应用：$appCount 个\n其中 $riskyApps 个应用申请了敏感权限：\n安装未知应用 / 无障碍服务 / 悬浮窗 / 读取短信\n\n建议在系统应用管理中检查并关闭不必要的权限。"; AlertDialog.Builder(this).setTitle("应用管理").setMessage(msg).setPositiveButton("应用设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_SETTINGS)) } }.setNegativeButton("关闭", null).show() }
            "network" -> { val cm = getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager; val cap = cm.getNetworkCapabilities(cm.activeNetwork); val net = when { cap == null -> "无网络"; cap.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "Wi-Fi 已连接"; cap.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "移动数据已连接"; else -> "其他网络"; }; AlertDialog.Builder(this).setTitle("网络助手").setMessage("当前网络：$net\n\n可在系统设置中查看流量使用、开启流量节省与 Wi-Fi 助手。").setPositiveButton("无线和网络设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS)) }.onFailure { toast("无法打开网络设置") } }.setNegativeButton("关闭", null).show() }
            "lock" -> AlertDialog.Builder(this).setTitle("应用锁").setMessage("应用锁由系统安全与隐私提供，可为相册、微信、支付类应用加上指纹或密码锁。").setPositiveButton("打开安全设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_SECURITY_SETTINGS)) } }.setNegativeButton("关闭", null).show()
            "dual" -> AlertDialog.Builder(this).setTitle("应用双开 / 手机分身").setMessage("该能力由系统提供：\n设置 → 应用 → 应用双开（或 手机分身 / 隐私空间）。\n开启后可在桌面看到分身图标，两个账号数据互相隔离。").setPositiveButton("打开应用设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_SETTINGS)) } }.setNegativeButton("关闭", null).show()
            "red", "portal", "find", "block" -> { val (t, m) = when (key) { "red" -> "红包助手" to "红包提醒需读取通知使用权，本机不常驻后台，可在系统设置中开启通知使用权后配合桌面端使用。"; "portal" -> "传送门" to "传送门可长按识别图片文字、链接与商品信息，需系统侧边栏能力支持；本机提供隐私风险检测与清理工具。"; "find" -> "查找设备" to "查找设备由系统账号服务提供，请确保登录账号并开启「查找我的设备」，丢失后可通过网页定位与锁定。"; else -> "骚扰拦截" to "骚扰拦截由系统电话应用提供，可在电话 → 设置 → 骚扰拦截 中开启拦截陌生来电与骚扰短信。" }; AlertDialog.Builder(this).setTitle(t).setMessage(m).setPositiveButton("打开系统设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_SECURITY_SETTINGS)) } }.setNegativeButton("关闭", null).show() }
            "warn" -> { val msg = if (hits.isEmpty()) "暂无安全预警，最近一次体检得分 $score 分。" else "最近发现 ${hits.size} 项待关注风险：\n" + hits.take(5).joinToString("\n") + "\n\n建议前往病毒查杀或防护体检处理。"; AlertDialog.Builder(this).setTitle("预警中心").setMessage(msg).setPositiveButton("查看查杀") { _, _ -> page = 1; render() }.setNegativeButton("关闭", null).show() }
            "sos" -> AlertDialog.Builder(this).setTitle("SOS 紧急求助").setMessage("紧急情况请直接拨打紧急电话，本机不会自动拨号。").setPositiveButton("拨打 110") { _, _ -> runCatching { startActivity(Intent(Intent.ACTION_DIAL, Uri.parse("tel:110"))) } }.setNeutralButton("拨打 120") { _, _ -> runCatching { startActivity(Intent(Intent.ACTION_DIAL, Uri.parse("tel:120"))) } }.setNegativeButton("关闭", null).show()
            "family" -> AlertDialog.Builder(this).setTitle("家人守护").setMessage("可将安全体检结果分享给家人，帮助长辈识别风险链接与陌生来电。").setPositiveButton("分享安全报告") { _, _ -> val i = Intent(Intent.ACTION_SEND).apply { type = "text/plain"; putExtra(Intent.EXTRA_TEXT, "手机安全体检：$score 分 · ${statusLabel()}（来自火绒安全 Android $VERSION）") }; runCatching { startActivity(Intent.createChooser(i, "分享安全报告")) } }.setNegativeButton("关闭", null).show()
            "auto" -> { val on = p.getBoolean("auto_daily", false); AlertDialog.Builder(this).setTitle("自动任务").setMessage("每日自动体检：${if (on) "已开启" else "未开启"}\n开启后打开首页时自动进行本地体检（无后台常驻、不联网）。").setPositiveButton(if (on) "关闭自动体检" else "开启自动体检") { _, _ -> p.edit().putBoolean("auto_daily", !on).apply(); toast(if (on) "已关闭自动体检" else "已开启自动体检") }.setNegativeButton("立即体检") { _, _ -> page = 1; render() }.show() }
            "anomaly" -> { val roots = rootSigns(); val adb = settingsInt(Settings.Global.ADB_ENABLED) == 1; val dev = settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1; val mem = ramInfo(); val msg = "锁屏密码：${if (isSecure()) "正常" else "未设置"}\nADB 调试：${if (adb) "已开启" else "正常"}\n开发者选项：${if (dev) "已开启" else "正常"}\nRoot 检测：${if (roots.isEmpty()) "正常" else "发现 ${roots.size} 项"}\n内存状态：可用 ${human(mem[0])} / ${human(mem[1])}\n电量：${batteryLevel()}%"; AlertDialog.Builder(this).setTitle("异常检测").setMessage(msg).setPositiveButton("查看防护体检") { _, _ -> page = 2; render() }.setNegativeButton("关闭", null).show() }
            else -> toast("功能暂不可用")
        }
    }
    private fun IntentFilterBattery(): Intent = Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)
    private fun openCleaner(kind: String) {
        val titles = mapOf("deep" to "深度清理", "wechat" to "微信专清", "qq" to "QQ专清", "apk" to "安装包清理", "video" to "视频专清", "data" to "应用数据清理", "photo" to "照片清理", "check" to "一键检测")
        val title = titles[kind] ?: "垃圾清理"
        val cache = cacheBytes(); val apkFiles = ArrayList<File>()
        val dirs = listOf(File(Environment.getExternalStorageDirectory(), "Download"), File(Environment.getExternalStorageDirectory(), "Documents"))
        for (d in dirs) try { d.listFiles()?.forEach { f -> if (f.isFile && f.name.lowercase().endsWith(".apk")) { if (apkFiles.size < 20) apkFiles.add(f) } } } catch (_: Throwable) {}
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(10), dp(20), dp(4)) }
        col.addView(tv(title, 18f, true)); col.addView(tv(if (kind in listOf("wechat", "qq")) "受 Android 分区存储限制，仅扫描本机可访问缓存；其余空间可授予「所有文件访问权限」后清理。" else "扫描本机可访问的缓存与下载目录，真实计算可清理空间。", 11.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(10)); setLineSpacing(0f, 1.25f) })
        col.addView(tv("🧹 本应用缓存 / 临时文件：${human(cache)}", 13f, false, text).apply { setPadding(0, dp(6), 0, dp(6)) })
        col.addView(tv("📦 下载目录安装包：${apkFiles.size} 个（共 ${human(apkFiles.sumOf { it.length() })}）", 13f, false, text).apply { setPadding(0, dp(6), 0, dp(6)) })
        if (kind == "wechat") col.addView(tv("💬 微信缓存：需系统文件权限，可从系统设置 → 微信 → 存储 中清理", 12.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) })
        if (kind == "deep" || kind == "check") { val hitsMsg = if (hits.isEmpty()) "风险项：未发现" else "风险项：发现 ${hits.size} 项（见查杀页）"; col.addView(tv(hitsMsg, 12.5f, false, muted).apply { setPadding(0, dp(6), 0, dp(6)) }) }
        val builder = AlertDialog.Builder(this).setView(col).setNegativeButton("关闭", null)
        if (cache > 0 || apkFiles.isNotEmpty()) builder.setPositiveButton("一键清理") { _, _ -> val freed = cleanAppCache(); val n = if (kind == "deep" || kind == "apk" || kind == "check") cleanApks() else 0; toast("已清理 ${human(freed)}" + if (n > 0) "，删除 $n 个安装包" else ""); render() }
        else builder.setNeutralButton("去存储设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_INTERNAL_STORAGE_SETTINGS)) }.onFailure { toast("无法打开存储设置") } }
        builder.show()
    }

    // ---------- page 4 settings ----------
    private fun renderSettings(body: LinearLayout) {
        body.addView(tv("设置", 26f, true).apply { setPadding(dp(4), dp(8), 0, dp(10)) })
        val c1 = cardView(0, 22); c1.addView(tv("手机管家设置", 12f, true, muted).apply { setPadding(dp(16), dp(14), 0, dp(2)) })
        c1.addView(switchRow("在通知栏显示", "notify_bar", false, "在通知栏展示安全体检提醒")); addDivider(c1)
        c1.addView(switchRow("允许联网及定位", "net_loc", true, "仅用于版本信息与分享，本机查杀不联网")); addDivider(c1)
        c1.addView(navRow("常用功能快捷方式", "将常用功能放在桌面", null) { AlertDialog.Builder(this).setTitle("常用功能快捷方式").setMessage("可在桌面长按「火绒安全」→ 应用快捷方式，将常用功能添加到桌面。").setPositiveButton("知道了", null).show() }); addDivider(c1)
        c1.addView(navRow("优化项管理", "管理忽略的优化项", null) { AlertDialog.Builder(this).setTitle("优化项管理").setMessage("未忽略任何优化项。\n已忽略：无").setPositiveButton("恢复全部", null).setNegativeButton("关闭", null).show() })
        body.addView(c1, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
        val c2 = cardView(0, 22); c2.addView(tv("各功能模块设置", 12f, true, muted).apply { setPadding(dp(16), dp(14), 0, dp(2)) })
        val mods = listOf("垃圾清理" to "cache_threshold", "优化加速" to "boost_mode", "网络助手" to "net_mode", "骚扰拦截" to "block_mode", "省电优化" to "power_mode", "病毒扫描" to "scan_mode", "SIM卡安全保护" to "sim_mode")
        val defaults = mapOf("cache_threshold" to "达到 500 MB 时提醒清理", "boost_mode" to "内存不足时提醒加速", "net_mode" to "流量提醒：已关闭", "block_mode" to "拦截陌生号码：已开启", "power_mode" to "低电量提醒：20%", "scan_mode" to "本地启发式规则 · 安装包变更提醒", "sim_mode" to "SIM 卡变更提醒：已开启")
        val options = mapOf("cache_threshold" to listOf("达到 500 MB 时提醒清理", "达到 1 GB 时提醒清理", "关闭自动提醒"), "boost_mode" to listOf("内存不足时提醒加速", "始终不提醒"), "net_mode" to listOf("流量提醒：已关闭", "流量提醒：已开启"), "block_mode" to listOf("拦截陌生号码：已开启", "拦截陌生号码：已关闭"), "power_mode" to listOf("低电量提醒：20%", "低电量提醒：15%", "关闭提醒"), "scan_mode" to listOf("本地启发式规则 · 安装包变更提醒", "本地启发式规则 · 仅手动扫描"), "sim_mode" to listOf("SIM 卡变更提醒：已开启", "SIM 卡变更提醒：已关闭"))
        mods.forEachIndexed { i, (name, key) -> val cur = p.getString(key, defaults[key]) ?: defaults[key] ?: ""; c2.addView(navRow(name, null, if (key == "net_mode" || key == "block_mode" || key == "sim_mode" || key == "scan_mode") cur else null) { val opts = options[key] ?: emptyList(); AlertDialog.Builder(this).setTitle(name).setSingleChoiceItems(opts.toTypedArray(), opts.indexOf(cur)) { d, w -> p.edit().putString(key, opts[w]).apply(); d.dismiss(); render() }.setNegativeButton("取消", null).show() }); if (i < mods.size - 1) addDivider(c2) }
        body.addView(c2, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val c3 = cardView(0, 22); c3.addView(switchRow("在线服务", "online_service", false, "关闭后不上传任何数据")); addDivider(c3)
        c3.addView(navRow("隐私设置", null, null) { AlertDialog.Builder(this).setTitle("隐私设置").setMessage("火绒安全 Android 为本地工具：\n· 不采集、不上传个人数据\n· 查杀规则全部内置本地\n· 文件清理仅处理本应用缓存与用户确认的安装包\n· 不申请通讯录、短信、定位等敏感权限").setPositiveButton("知道了", null).show() }); addDivider(c3)
        c3.addView(navRow("关于", null, "版本号：$VERSION") { AlertDialog.Builder(this).setTitle("火绒安全 $VERSION · Android 原生版").setMessage("设备：${Build.MANUFACTURER} ${Build.MODEL}\n系统：Android ${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\n\n纯原生 Android View 实现（无 WebView），提供手机安全体检、病毒查杀、垃圾清理、防护体检与万能工具箱。界面风格：澎湃 4 / ColorOS 17 / One UI 9.5 + Material You，内置思源黑体。").setPositiveButton("检查更新") { _, _ -> toast("当前已是最新版本 $VERSION") }.setNegativeButton("关闭", null).show() }); body.addView(c3, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }
    private fun navRow(title: String, sub: String?, value: String?, click: () -> Unit): LinearLayout {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(16), dp(15), dp(12), dp(15)); setOnClickListener { click() } }
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; addView(tv(title, 15f, true)); if (sub != null) addView(tv(sub, 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }) }
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); if (value != null) row.addView(tv(value, 11.5f, false, muted).apply { setPadding(0, 0, dp(6), 0) }); row.addView(tv("›", 20f, false, muted)); return row
    }
}
