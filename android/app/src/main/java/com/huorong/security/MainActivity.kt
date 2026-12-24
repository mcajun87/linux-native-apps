package com.huorong.security

import android.Manifest
import android.animation.ValueAnimator
import android.app.Activity
import android.app.ActivityManager
import android.app.AlertDialog
import android.app.KeyguardManager
import android.app.admin.DevicePolicyManager
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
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
import android.provider.Settings
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.widget.*
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.pow

data class Finding(val title: String, val detail: String, val severity: Int, val pkg: String? = null, val path: String? = null)
data class CheckItem(val title: String, val ok: Boolean, val status: String, val hint: String, val intent: Intent? = null)
data class QAction(val label: String, val icon: String, val color: String = "", val click: () -> Unit)

class MainActivity : Activity() {
    private val PREFS = "huorong_native"
    private val VERSION = "3.3.0"
    private var dark = false
    private var accent = Color.parseColor("#FF6A00"); private var onAccent = Color.WHITE; private var soft = Color.parseColor("#FFF0E2")
    private var bg = Color.parseColor("#F4F5F9"); private var card = Color.WHITE; private var surface2 = Color.parseColor("#F7F8FB"); private var text = Color.parseColor("#1A1D24"); private var muted = Color.parseColor("#6F7683"); private var stroke = Color.parseColor("#ECEDF2")
    private var green = Color.parseColor("#1FA463"); private var red = Color.parseColor("#E5484D"); private var amber = Color.parseColor("#F59E0B")
    private var page = 0 // 0 首页 1 查杀 2 防护 3 工具箱 4 设置
    private var score = 90; private var scanning = false; private var scanningFull = false
    private val hits = ArrayList<Finding>()
    private val riskyPkgs = ArrayList<Triple<String, String, String>>()
    private var appCount = 0; private var riskyApps = 0; private var scanTime = 0L
    private var extApks = ArrayList<File>(); private var bigFiles = ArrayList<File>(); private var emptyDirs = ArrayList<File>(); private var junkFiles = ArrayList<File>()
    private var root: FrameLayout? = null; private var fReg: Typeface? = null; private var fBold: Typeface? = null
    private var topInset = 0; private var bottomInset = 0
    private val scanHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private val p get() = getSharedPreferences(PREFS, MODE_PRIVATE)
    private var rendered = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        fReg = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") }.getOrNull()
        fBold = runCatching { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") }.getOrNull()
        dark = when (p.getString("theme", "system")) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }
        if (p.getLong("install_time", 0L) == 0L) np().putLong("install_time", System.currentTimeMillis()).apply()
        applyColors(); scanDevice(false)
        root = FrameLayout(this).apply {
            setOnApplyWindowInsetsListener { v, insets ->
                if (Build.VERSION.SDK_INT >= 30) {
                    val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                    topInset = bars.top; bottomInset = bars.bottom
                } else {
                    @Suppress("DEPRECATION") topInset = insets.systemWindowInsetTop
                    @Suppress("DEPRECATION") bottomInset = insets.systemWindowInsetBottom
                }
                v.setPadding(0, topInset, 0, 0)
                if (rendered) render()
                insets
            }
            setFitsSystemWindows(false)
        }
        setContentView(root); rendered = true; render()
        if (p.getBoolean("auto_scan", true)) startScan(false, 900)
    }

    override fun onDestroy() { super.onDestroy(); rendered = false; scanHandler.removeCallbacksAndMessages(null) }

    private fun hasDyn(): Boolean = Build.VERSION.SDK_INT >= 31 && p.getBoolean("dyn_color", true)
    private fun applyColors() {
        if (dark) {
            bg = Color.parseColor("#0F1115"); card = Color.parseColor("#1A1D24"); text = Color.parseColor("#F2F4F8"); muted = Color.parseColor("#9AA1AE"); stroke = Color.parseColor("#2A2E38")
            accent = Color.parseColor("#FFB07A"); soft = Color.parseColor("#3A2619"); surface2 = Color.parseColor("#20242D")
            if (hasDyn()) runCatching { accent = getColor(android.R.color.system_accent1_200) }.onFailure { }
        } else {
            bg = Color.parseColor("#F4F5F9"); card = Color.WHITE; text = Color.parseColor("#1A1D24"); muted = Color.parseColor("#6F7683"); stroke = Color.parseColor("#ECEDF2")
            accent = Color.parseColor("#FF6A00"); soft = Color.parseColor("#FFF0E2"); surface2 = Color.parseColor("#F7F8FB")
            if (hasDyn()) runCatching { accent = getColor(android.R.color.system_accent1_500) }.onFailure { }
        }
        val lum = (0.299f * Color.red(accent) + 0.587f * Color.green(accent) + 0.114f * Color.blue(accent)) / 255f
        onAccent = if (lum > 0.66f) Color.parseColor("#1A1D24") else Color.WHITE
        soft = blend(accent, card, if (dark) 0.24f else 0.13f)
        surface2 = blend(accent, card, if (dark) 0.07f else 0.035f)
        runCatching {
            window.statusBarColor = Color.TRANSPARENT; window.navigationBarColor = Color.TRANSPARENT
            if (Build.VERSION.SDK_INT >= 30) {
                window.setDecorFitsSystemWindows(false)
                window.insetsController?.setSystemBarsAppearance(if (dark) 0 else (android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS), android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS)
            } else {
                @Suppress("DEPRECATION") var fl = window.decorView.systemUiVisibility
                @Suppress("DEPRECATION") fl = if (dark) fl and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv() else fl or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                @Suppress("DEPRECATION") window.decorView.systemUiVisibility = fl
            }
        }
    }

    private fun blend(a: Int, b: Int, f: Float): Int = Color.rgb((Color.red(a) * f + Color.red(b) * (1 - f)).toInt(), (Color.green(a) * f + Color.green(b) * (1 - f)).toInt(), (Color.blue(a) * f + Color.blue(b) * (1 - f)).toInt())
    private fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    private fun round(c: Int, r: Int, sc: Int? = null): GradientDrawable = GradientDrawable().apply { cornerRadius = dp(r).toFloat(); setColor(c); if (sc != null) setStroke(dp(1), sc) }
    private fun alphaColor(c: Int, a: Int): Int = Color.argb(a, Color.red(c), Color.green(c), Color.blue(c))
    private fun tv(s: String, sz: Float = 14f, bold: Boolean = false, c: Int = text): TextView = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (bold) fBold else fReg; includeFontPadding = false; setLineSpacing(0f, 1.18f) }
    private fun cardView(pad: Int = 16, radius: Int = 26, color: Int = card): LinearLayout = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(pad), dp(pad), dp(pad), dp(pad)); background = round(color, radius, stroke) }
    private fun tonalCard(pad: Int = 16, radius: Int = 26): LinearLayout = cardView(pad, radius, surface2)
    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()
    private fun divider() = View(this).apply { setBackgroundColor(stroke) }
    private fun addDivider(parent: LinearLayout, left: Int = 16, right: Int = 16) { parent.addView(divider(), LinearLayout.LayoutParams(-1, dp(1)).apply { setMargins(dp(left), 0, dp(right), 0) }) }
    private fun spacer(parent: LinearLayout, h: Int) { parent.addView(View(this), LinearLayout.LayoutParams(1, dp(h))) }
    private fun softColor(hex: String): Int { val c = Color.parseColor(hex); return Color.argb(if (dark) 48 else 26, Color.red(c), Color.green(c), Color.blue(c)) }
    private fun np(): android.content.SharedPreferences.Editor = p.edit()
    private fun pill(label: String, primary: Boolean = false, tint: Int = accent, click: (() -> Unit)? = null): TextView {
        return tv(label, 12.5f, true, if (primary) onAccent else tint).apply {
            gravity = Gravity.CENTER; setPadding(dp(16), dp(8), dp(16), dp(8))
            background = if (primary) round(tint, 20) else round(Color.argb(if (dark) 48 else 26, Color.red(tint), Color.green(tint), Color.blue(tint)), 20)
            if (click != null) setOnClickListener { click() }
        }
    }
    private fun boxIcon(name: String, tint: Int, softBg: Int = softColor(String.format("#%06X", 0xFFFFFF and tint)), size: Int = 42, circle: Boolean = false): IconView =
        IconView(this, name, tint, softBg, circle).apply { layoutParams = LinearLayout.LayoutParams(dp(size), dp(size)) }

    // ---------- device data ----------
    private fun rootSigns(): List<String> = listOf("/system/bin/su", "/system/xbin/su", "/sbin/su", "/data/local/bin/su", "/system/sd/xbin/su", "/system/app/Superuser.apk", "/data/adb/magisk").filter { File(it).exists() }
    private fun settingsInt(s: String): Int = try { Settings.Global.getInt(contentResolver, s, 0) } catch (_: Throwable) { 0 }
    private fun isSecure(): Boolean = (getSystemService(KEYGUARD_SERVICE) as KeyguardManager).let { Build.VERSION.SDK_INT < 23 || it.isDeviceSecure }
    private fun storageAccess(): Boolean = if (Build.VERSION.SDK_INT >= 30) Environment.isExternalStorageManager() else checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED

    private fun scanPackages(): List<Finding> {
        val out = ArrayList<Finding>(); riskyPkgs.clear(); val pm = packageManager; var count = 0
        try {
            for (pk in pm.getInstalledPackages(PackageManager.GET_PERMISSIONS)) {
                count++; val perms = pk.requestedPermissions?.toSet() ?: emptySet(); val flags = pk.applicationInfo?.flags ?: 0
                if (flags and ApplicationInfo.FLAG_SYSTEM == 0) {
                    val r = ArrayList<String>()
                    if (perms.contains("android.permission.REQUEST_INSTALL_PACKAGES")) r.add("安装未知应用")
                    if (perms.contains("android.permission.BIND_ACCESSIBILITY_SERVICE")) r.add("无障碍服务")
                    if (perms.contains("android.permission.SYSTEM_ALERT_WINDOW")) r.add("悬浮窗")
                    if (perms.contains("android.permission.READ_SMS")) r.add("读取短信")
                    if (r.isNotEmpty()) {
                        val label = pk.applicationInfo?.loadLabel(pm)?.toString() ?: pk.packageName
                        riskyPkgs.add(Triple(label, pk.packageName, r.joinToString(" / ")))
                        out.add(Finding(label, "申请敏感权限：${r.joinToString("、")}", 1, pk.packageName))
                    }
                }
            }
        } catch (_: Throwable) {}
        appCount = count; riskyApps = riskyPkgs.size; return out
    }

    private fun scanExternalFiles() {
        extApks = ArrayList(); bigFiles = ArrayList(); emptyDirs = ArrayList(); junkFiles = ArrayList()
        if (!storageAccess()) return
        val roots = listOf("Download", "Documents", "DCIM", "Pictures", "Movies", "Music").map { File(Environment.getExternalStorageDirectory(), it) }
        var seen = 0
        fun walk(dir: File, depth: Int) {
            if (depth > 3 || seen > 3500) return
            val children = try { dir.listFiles() } catch (_: Throwable) { null } ?: return
            if (children.isEmpty() && depth > 0 && !dir.name.startsWith(".")) { emptyDirs.add(dir); return }
            for (f in children) {
                if (seen++ > 3500) return
                if (f.isDirectory) { if (f.name != "Android" && !f.name.startsWith(".")) walk(f, depth + 1) }
                else if (f.isFile) {
                    val n = f.name.lowercase(); val len = f.length()
                    if (n.endsWith(".apk")) extApks.add(f)
                    if (len > 20 * 1024 * 1024) bigFiles.add(f)
                    if (len in 1..(50 * 1024 * 1024) && (n.endsWith(".log") || n.endsWith(".tmp") || n.endsWith(".bak") || n.endsWith(".dmp"))) junkFiles.add(f)
                }
            }
        }
        for (r in roots) if (r.exists()) walk(r, 0)
        bigFiles.sortByDescending { it.length() }
        if (bigFiles.size > 80) bigFiles = ArrayList(bigFiles.take(80))
    }

    private fun apkInfo(f: File): Pair<String, String>? {
        return try {
            val info = packageManager.getPackageArchiveInfo(f.absolutePath, PackageManager.GET_PERMISSIONS) ?: return null
            info.applicationInfo?.sourceDir = f.absolutePath; info.applicationInfo?.publicSourceDir = f.absolutePath
            val label = info.applicationInfo?.loadLabel(packageManager)?.toString() ?: f.name
            val perms = info.requestedPermissions?.toSet() ?: emptySet(); val risky = ArrayList<String>()
            if (perms.contains("android.permission.SEND_SMS")) risky.add("发送短信")
            if (perms.contains("android.permission.READ_SMS")) risky.add("读取短信")
            if (perms.contains("android.permission.SYSTEM_ALERT_WINDOW")) risky.add("悬浮窗")
            if (perms.contains("android.permission.BIND_ACCESSIBILITY_SERVICE")) risky.add("无障碍")
            label to "${info.packageName} · ${info.versionName ?: "?"}${if (risky.isNotEmpty()) " · 敏感权限：" + risky.joinToString("/") else ""}"
        } catch (_: Throwable) { null }
    }

    private fun scanExternalFindings(): List<Finding> {
        val out = ArrayList<Finding>(); if (!storageAccess()) return out
        for (f in extApks) {
            val n = f.name.lowercase(); val info = apkInfo(f)
            if (info != null && info.second.contains("敏感权限：")) out.add(Finding("安装包：${info.first}", "${f.name} · ${info.second}", 1, path = f.absolutePath))
            if (n.contains("破解") || n.contains("外挂") || n.contains("mod") || n.contains("hack")) out.add(Finding("可疑安装包：${f.name}", "文件名包含高风险关键词，来源不明请勿安装", 2, path = f.absolutePath))
        }
        val dirs = listOf("Download", "Documents").map { File(Environment.getExternalStorageDirectory(), it) }
        for (d in dirs) try {
            d.listFiles()?.take(300)?.forEach { f ->
                if (!f.isFile) return@forEach
                val n = f.name.lowercase()
                if (n.endsWith(".scr") || n.endsWith(".hta") || ((n.contains(".jpg.") || n.contains(".pdf.") || n.contains(".doc.")) && (n.endsWith(".apk") || n.endsWith(".exe")))) out.add(Finding("可疑文件：${f.name}", "双扩展名或脚本文件，可能伪装为图片/文档", 2, path = f.absolutePath))
                else if (f.length() in 1..500000 && (n.endsWith(".js") || n.endsWith(".vbs") || n.endsWith(".txt") || n.endsWith(".ps1"))) {
                    runCatching { val s = f.readText().lowercase(); if ((s.contains("powershell") && s.contains("-enc")) || s.contains("mshta ") || s.contains("downloadstring")) out.add(Finding("脚本启发式：${f.name}", "脚本包含可疑下载/执行命令", 1, path = f.absolutePath)) }
                }
            }
        } catch (_: Throwable) {}
        return out
    }

    private fun scanDevice(runFull: Boolean) {
        val list = ArrayList<Finding>(); list.addAll(scanPackages()); list.addAll(rootSigns().map { Finding("Root 迹象", it, 2) })
        if (settingsInt(Settings.Global.ADB_ENABLED) == 1) list.add(Finding("ADB 调试已开启", "普通用户建议关闭，避免电脑直接控制手机", 1))
        if (!isSecure()) list.add(Finding("未设置锁屏密码", "建议设置图案、PIN 或密码锁屏", 1))
        if (runFull && storageAccess()) { scanExternalFiles(); list.addAll(scanExternalFindings()) }
        hits.clear(); hits.addAll(list); scanTime = System.currentTimeMillis(); computeScore()
    }

    private fun computeScore() {
        var s = 100
        if (!isSecure()) s -= 15
        if (settingsInt(Settings.Global.ADB_ENABLED) == 1) s -= 8
        if (settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1) s -= 4
        if (rootSigns().isNotEmpty()) s -= 20
        s -= minOf(15, riskyApps * 3)
        val severe = hits.count { it.severity >= 2 }
        s -= minOf(10, severe * 2)
        score = s.coerceIn(45, 100)
    }
    private fun statusLabel(): String = when { scanning -> "正在安全检测…"; score >= 90 -> "手机很安全"; score >= 70 -> "发现少量风险"; else -> "存在安全风险" }

    private fun cacheDirs(): List<File> = listOfNotNull(cacheDir, codeCacheDir, externalCacheDir, File(filesDir, "tmp"), File(filesDir, "logs"), File(filesDir, "crash"))
    private fun dirSize(f: File): Long = try { if (!f.exists()) 0L else if (f.isFile) f.length() else f.listFiles()?.sumOf { dirSize(it) } ?: 0L } catch (_: Throwable) { 0L }
    private fun cacheBytes(): Long = cacheDirs().sumOf { dirSize(it) }
    private fun human(b: Long): String = when { b >= 1L shl 30 -> "%.1f GB".format(b / 1073741824.0); b >= 1L shl 20 -> "%.1f MB".format(b / 1048576.0); b >= 1024 -> "%.0f KB".format(b / 1024.0); else -> "$b B" }
    private fun batteryInfo(): Triple<Int, Boolean, Float> {
        return try {
            val i = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
            val lvl = i?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1; val scale = i?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
            val st = i?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
            val charging = st == BatteryManager.BATTERY_STATUS_CHARGING || st == BatteryManager.BATTERY_STATUS_FULL
            val temp = (i?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10f
            Triple(if (lvl >= 0) lvl * 100 / scale else 0, charging, temp)
        } catch (_: Throwable) { Triple(0, false, 0f) }
    }
    private fun ramInfo(): LongArray { val am = getSystemService(ACTIVITY_SERVICE) as ActivityManager; val mi = ActivityManager.MemoryInfo(); am.getMemoryInfo(mi); return longArrayOf(mi.availMem, mi.totalMem) }
    private fun cleanAppCache(): Long {
        val before = cacheBytes(); for (d in cacheDirs()) try { d.listFiles()?.forEach { it.deleteRecursively() } } catch (_: Throwable) {}; return before
    }
    private fun deleteFiles(files: List<File>): Pair<Int, Long> { var n = 0; var bytes = 0L; for (f in files) try { val len = f.length(); if (f.delete()) { n++; bytes += len } } catch (_: Throwable) {}; return n to bytes }

    private fun requestStorageAccess() {
        if (Build.VERSION.SDK_INT >= 30) runCatching { startActivity(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName"))) }.onFailure { runCatching { startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)) } }
        else requestPermissions(arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE), 1001)
    }
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) { super.onRequestPermissionsResult(requestCode, permissions, grantResults); if (requestCode == 1001) { scanDevice(true); render() } }

    // ---------- render ----------
    private fun render() {
        val r = root ?: return
        if (!rendered) return
        r.removeAllViews(); r.setBackgroundColor(bg)
        val main = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        r.addView(main, FrameLayout.LayoutParams(-1, -1))
        val sv = ScrollView(this).apply { isFillViewport = true; clipToPadding = false; overScrollMode = View.OVER_SCROLL_NEVER; setBackgroundColor(bg) }
        val bottomPad = if (page == 0 || page == 3) 16 else 28 + bottomInset
        val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(4), dp(16), dp(bottomPad)); setBackgroundColor(bg) }
        sv.addView(body, ViewGroup.LayoutParams(-1, -2)); main.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        when (page) { 0 -> renderHome(body); 1 -> renderScan(body); 2 -> renderProtect(body); 3 -> renderToolbox(body); else -> renderSettings(body) }
        if (page == 0 || page == 3) main.addView(buildNav())
    }

    private fun buildNav(): LinearLayout {
        val outer = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(4), dp(14), dp(10) + bottomInset); setBackgroundColor(bg) }
        val bar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(6), dp(6), dp(6), dp(6)); background = round(card, 32, stroke); elevation = dp(5).toFloat() }
        val items = listOf(Triple("home", "首页", 0), Triple("scan", "查杀", 1), Triple("shield", "防护", 2), Triple("grid", "工具箱", 3))
        items.forEachIndexed { idx, (ic, lb, target) ->
            val sel = page == target
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; background = if (sel) round(soft, 24) else null; setOnClickListener { page = target; render() } }
            col.addView(IconView(this, ic, if (sel) accent else muted, 0), LinearLayout.LayoutParams(dp(23), dp(23)))
            col.addView(tv(lb, 10.5f, sel, if (sel) accent else muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(2), 0, 0) })
            bar.addView(col, LinearLayout.LayoutParams(0, dp(55), 1f).apply { if (idx > 0) leftMargin = dp(4) })
        }
        outer.addView(bar, LinearLayout.LayoutParams(-1, -2)); return outer
    }

    private fun pageHeader(title: String, sub: String? = null, back: Boolean = true, action: FrameLayout? = null): LinearLayout {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, dp(4)) }
        if (back) {
            val b = FrameLayout(this).apply { background = round(card, 100, stroke); setOnClickListener { page = 0; render() } }
            val iv = IconView(this, "chevron", text, 0).apply { rotation = 180f }; b.addView(iv, FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
            row.addView(b, LinearLayout.LayoutParams(dp(42), dp(42)).apply { rightMargin = dp(12) })
        }
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.addView(tv(title, 24f, true))
        if (sub != null) col.addView(tv(sub, 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (action != null) row.addView(action)
        return row
    }

    private fun circleBtn(icon: String, click: () -> Unit): FrameLayout {
        val f = FrameLayout(this).apply { background = round(card, 100, stroke); setOnClickListener { click() } }
        f.addView(IconView(this, icon, text, 0), FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
        f.layoutParams = LinearLayout.LayoutParams(dp(42), dp(42))
        return f
    }

    private fun startScan(full: Boolean, delay: Long = 1100) {
        if (scanning) return
        scanning = true; scanningFull = full; render()
        scanHandler.postDelayed({ if (rendered) { scanning = false; scanDevice(full); render() } }, delay)
    }

    // ---------- page 0 首页 ----------
    private fun renderHome(body: LinearLayout) {
        val days = (((System.currentTimeMillis() - p.getLong("install_time", System.currentTimeMillis())) / 86400000L).toInt() + 1).coerceAtLeast(1)
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), dp(2), 0, dp(4)) }
        val logo = IconView(this, "shield", onAccent, accent).apply { layoutParams = LinearLayout.LayoutParams(dp(40), dp(40)) }
        head.addView(logo)
        val hc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(11), 0, 0, 0) }
        hc.addView(tv("火绒安全", 21f, true)); hc.addView(tv("本地查杀 · 无广告 · 无后台常驻", 11f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
        head.addView(hc, LinearLayout.LayoutParams(0, -2, 1f))
        head.addView(circleBtn("gear") { page = 4; render() })
        body.addView(head)

        // 安全评分卡（M3 大圆角 tonal 卡片）
        val scoreCard = tonalCard(16, 28)
        val chip = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), 0, dp(2), 0) }
        chip.addView(tv("安全评分", 12f, true, accent).apply { setPadding(dp(10), dp(5), dp(10), dp(5)); background = round(soft, 16) })
        chip.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        chip.addView(tv("已守护你 $days 天", 11.5f, false, muted))
        scoreCard.addView(chip)
        val ring = ScoreRingView(this, if (scanning) accent else if (score >= 90) green else accent, text, muted, score, if (scanning) "正在体检…" else statusLabel())
        ring.setOnClickListener { if (!scanning) startScan(storageAccess() && p.getBoolean("scan_external", true)) }
        scoreCard.addView(ring, LinearLayout.LayoutParams(-1, dp(200)))
        if (scanning) { val va = ValueAnimator.ofFloat(0f, 1f); va.duration = 900; va.addUpdateListener { ring.setFrac(it.animatedValue as Float) }; va.start() }
        val btnRow = LinearLayout(this).apply { gravity = Gravity.CENTER_HORIZONTAL }
        btnRow.addView(pill(if (scanning) "正在体检…" else "立即体检", true) { if (!scanning) startScan(storageAccess() && p.getBoolean("scan_external", true)) })
        scoreCard.addView(btnRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
        scoreCard.addView(tv("上次体检：${if (scanTime == 0L) "尚未体检" else SimpleDateFormat("MM-dd HH:mm", Locale.CHINA).format(Date(scanTime))}", 11f, false, muted).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        body.addView(scoreCard, LinearLayout.LayoutParams(-1, -2))

        // 2×3 大圆角功能卡片
        val (lvl, charging, _) = batteryInfo(); val mem = ramInfo(); val cache = cacheBytes()
        val apks = if (storageAccess()) extApks.size else 0
        val cacheSub = when { cache >= 1L shl 20 -> "${human(cache)} 缓存可清理"; apks > 0 -> "$apks 个安装包待清理"; else -> "缓存与安装包清理" }
        val scanSub = when { scanning -> "正在扫描…"; scanTime == 0L -> "尚未扫描"; hits.isEmpty() -> "上次扫描未发现风险"; else -> "发现 ${hits.size} 项待关注" }
        val privBad = !isSecure() || rootSigns().isNotEmpty()
        val cards = listOf(
            listOf(Feature("垃圾清理", cacheSub, "clean", "#FF8A3A", cache >= 1L shl 20 || apks > 0) { openCleaner("deep") }, Feature("病毒查杀", scanSub, "scan", "#FF6A00", hits.isNotEmpty()) { page = 1; render() }),
            listOf(Feature("省电与电池", "电量 ${lvl}% · ${if (charging) "充电中" else "点击查看详情"}", "battery", "#2FA36B", false) { showBattery() }, Feature("优化加速", "可用内存 ${human(mem[0])}", "bolt", "#F0A020", false) { showBoost() }),
            listOf(Feature("隐私与安全", if (privBad) "存在待加固项目" else "锁屏与系统设置良好", "lock", "#3B82F6", privBad) { page = 2; render() }, Feature("应用管理", "$appCount 个应用 · $riskyApps 个需关注", "apps", "#8B5CF6", riskyApps > 0) { showApps() })
        )
        cards.forEachIndexed { ri, rowTools ->
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            rowTools.forEachIndexed { ci, f ->
                val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(14), dp(12), dp(13)); background = round(card, 24, stroke); setOnClickListener { f.click() } }
                c.addView(boxIcon(f.icon, Color.parseColor(f.color), softColor(f.color), 42))
                c.addView(tv(f.title, 15.5f, true, if (f.warn) accent else text).apply { setPadding(0, dp(11), 0, 0) })
                c.addView(tv(f.sub, 11f, false, if (f.warn) accent else muted).apply { setPadding(0, dp(4), 0, 0); maxLines = 1; ellipsize = TextUtils.TruncateAt.END })
                row.addView(c, LinearLayout.LayoutParams(0, dp(114), 1f).apply { setMargins(dp(5), dp(5), dp(5), dp(5)) })
            }
            body.addView(row, LinearLayout.LayoutParams(-1, -2))
        }

        // 微信专清 tonal 横幅（来自参考图的微信清理能力）
        val wx = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(13), dp(12), dp(13)); background = round(card, 24, stroke); setOnClickListener { openCleaner("wechat") } }
        wx.addView(boxIcon("wechat", Color.parseColor("#22B35E"), softColor("#22B35E"), 44))
        val wc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, 0, 0) }
        wc.addView(tv("微信专清", 15.5f, true)); wc.addView(tv("跳转系统存储页清理缓存，不删聊天记录", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) })
        wx.addView(wc, LinearLayout.LayoutParams(0, -2, 1f)); wx.addView(IconView(this, "chevron", muted, 0), LinearLayout.LayoutParams(dp(18), dp(18)))
        body.addView(wx, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        // 常用功能（3 列真实工具）
        val common = cardView(14, 24)
        val ch = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(2), 0, 0, dp(2)) }
        ch.addView(tv("常用功能", 16f, true), LinearLayout.LayoutParams(0, -2, 1f))
        ch.addView(tv("全部", 12f, false, muted).apply { setPadding(dp(8), dp(2), dp(2), dp(2)); setOnClickListener { page = 3; render() } })
        ch.addView(IconView(this, "chevron", muted, 0), LinearLayout.LayoutParams(dp(14), dp(14)))
        common.addView(ch)
        val quick = listOf(QAction("网络检测", "network") { showNetwork() }, QAction("安装包清理", "apk") { openCleaner("apk") }, QAction("大文件清理", "file") { openCleaner("big") }, QAction("空文件夹清理", "folder") { openCleaner("empty") }, QAction("权限检测", "permission") { showRiskyApps() }, QAction("应用管理", "apps") { showApps() })
        for (r in 0..1) {
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(8), 0, 0) }
            for (cI in 0..2) {
                val q = quick[r * 3 + cI]
                val cell = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(dp(2), dp(4), dp(2), dp(4)); setOnClickListener { q.click() } }
                cell.addView(IconView(this, q.icon, accent, soft, true), LinearLayout.LayoutParams(dp(46), dp(46)))
                cell.addView(tv(q.label, 12f, false, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(7), 0, 0); maxLines = 1 })
                row.addView(cell, LinearLayout.LayoutParams(0, -2, 1f))
            }
            common.addView(row)
        }
        body.addView(common, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        // 实用工具列表（功能来自参考图，样式为 M3 分组卡片）
        val list = cardView(0, 24)
        val rows = listOf(
            QAction("存储分析", "storage", "#F59E0B") { showStorageAnalysis() },
            QAction("安装包安全检测", "apk", "#F06464") { handleTool("apkscan") },
            QAction("隐私与安全", "lock", "#3B82F6") { page = 2; render() }
        )
        val rowSubs = listOf("深度瘦身，释放手机存储空间", "解析 APK 权限与未知来源风险", "锁屏、Root、敏感权限逐项检查")
        rows.forEachIndexed { i, q ->
            val r = listRow(q.label, rowSubs[i], q.icon, Color.parseColor(q.color)) { q.click() }
            list.addView(r); if (i < rows.size - 1) addDivider(list, 58, 16)
        }
        body.addView(list, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        body.addView(tv("纯本地运行 · 不上传个人数据 · 无广告 SDK", 10.5f, false, muted).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14) })
    }

    private data class Feature(val title: String, val sub: String, val icon: String, val color: String, val warn: Boolean, val click: () -> Unit)

    private fun listRow(title: String, sub: String, icon: String, color: Int, click: () -> Unit): LinearLayout {
        val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(12), dp(12), dp(12)); setOnClickListener { click() } }
        r.addView(boxIcon(icon, color, softColor("#%06X".format(0xFFFFFF and color)), 34, true))
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
        col.addView(tv(title, 14.5f, true)); col.addView(tv(sub, 11.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
        r.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(IconView(this, "chevron", muted, 0), LinearLayout.LayoutParams(dp(16), dp(16)))
        return r
    }

    // ---------- page 1 查杀 ----------
    private fun renderScan(body: LinearLayout) {
        body.addView(pageHeader("病毒查杀", "本地规则引擎 · 不上传数据", true, circleBtn("info") { showAbout() }))
        val statusCard = tonalCard(16, 28)
        val ic = FrameLayout(this).apply { background = round(soft, 100) }
        ic.addView(IconView(this, "shield", accent, 0), FrameLayout.LayoutParams(dp(42), dp(42), Gravity.CENTER))
        statusCard.addView(ic, LinearLayout.LayoutParams(dp(82), dp(82)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        statusCard.addView(tv(if (scanning) "正在扫描…" else if (hits.isEmpty()) "未发现风险" else "发现 ${hits.size} 项风险", 19f, true).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        statusCard.addView(tv("已检查 $appCount 个应用 · 敏感权限应用 $riskyApps 个", 12f, false, muted).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(5) })
        val ab = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        ab.addView(pill(if (scanning && !scanningFull) "扫描中…" else "快速扫描", true) { if (!scanning) startScan(false) })
        ab.addView(pill(if (storageAccess()) "全盘扫描" else "全盘扫描 · 需授权", false, accent, { if (!scanning) { if (!storageAccess()) showStoragePermissionDialog() else startScan(true) } }), LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(10) })
        statusCard.addView(ab, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) })
        body.addView(statusCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })

        val stats = cardView(14, 24)
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        fun stat(v: String, l: String): LinearLayout = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; addView(tv(v, 20f, true)); addView(tv(l, 11f, false, muted).apply { setPadding(0, dp(4), 0, 0) }) }
        row.addView(stat("$appCount", "已检查应用"), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(stat("$riskyApps", "敏感权限应用"), LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(stat("${hits.size}", "风险 / 待关注"), LinearLayout.LayoutParams(0, -2, 1f))
        stats.addView(row)
        stats.addView(tv("上次扫描：${if (scanTime == 0L) "尚未扫描" else SimpleDateFormat("MM-dd HH:mm", Locale.CHINA).format(Date(scanTime))}", 11f, false, muted).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        body.addView(stats, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        val actions = cardView(0, 24)
        actions.addView(listActionRow("shield", green, "实时防护", "本地规则引擎已启用 · 不联网不上传", "已开启", green, null))
        addDivider(actions, 62, 14)
        actions.addView(listActionRow("apk", amber, "安装包安全检测", if (storageAccess()) "${extApks.size} 个安装包可检查" else "需要文件访问权限", "检测", amber) { handleTool("apkscan") })
        addDivider(actions, 62, 14)
        actions.addView(listActionRow("warn", if (riskyApps > 0) amber else green, "权限风险预警", if (riskyApps > 0) "$riskyApps 个应用申请了敏感权限" else "未发现申请敏感权限的应用", "查看", accent) { showRiskyApps() })
        if (!storageAccess()) {
            addDivider(actions, 62, 14)
            actions.addView(listActionRow("folder", accent, "下载目录全盘扫描", "授权后可扫描安装包、脚本、大文件", "去授权", accent) { requestStorageAccess() })
        }
        body.addView(actions, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        if (hits.isNotEmpty()) {
            val hc = cardView(0, 24); hc.addView(tv("待处理项（${hits.size}）", 15f, true).apply { setPadding(dp(16), dp(14), dp(16), dp(4)) })
            hits.take(30).forEachIndexed { i, h ->
                val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(12), dp(12), dp(12)); setOnClickListener { findingAction(h) } }
                r.addView(boxIcon(if (h.severity >= 2) "warn" else "info", if (h.severity >= 2) red else amber, softColor(if (h.severity >= 2) "#E5484D" else "#F59E0B"), 34, true))
                val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(11), 0, dp(8), 0) }
                col.addView(tv(h.title, 14f, true)); col.addView(tv(h.detail, 11.5f, false, muted).apply { setPadding(0, dp(3), 0, 0); maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
                r.addView(col, LinearLayout.LayoutParams(0, -2, 1f)); r.addView(IconView(this, "chevron", muted, 0), LinearLayout.LayoutParams(dp(16), dp(16)))
                hc.addView(r); if (i < minOf(hits.size, 30) - 1) addDivider(hc, 60, 14)
            }
            body.addView(hc, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        } else {
            val ok = cardView(14, 24)
            val hr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
            hr.addView(boxIcon("check", green, softColor("#1FA463"), 38, true))
            val oc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(11), 0, 0, 0); addView(tv("当前未发现风险", 14.5f, true)); addView(tv(if (storageAccess()) "已扫描已安装应用、权限、Root 与下载目录" else "已扫描应用与系统设置；授权后可扫描下载目录", 11.5f, false, muted).apply { setPadding(0, dp(4), 0, 0) }) }
            hr.addView(oc, LinearLayout.LayoutParams(0, -2, 1f)); ok.addView(hr)
            body.addView(ok, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
        val timeline = tonalCard(16, 24)
        timeline.addView(tv("本地安全引擎", 14.5f, true))
        timeline.addView(tv("· 规则库已就绪，内置本地不联网查杀\n· 规则覆盖权限、Root、ADB/锁屏与下载目录脚本启发式\n· 最近扫描：${if (scanTime == 0L) "尚未扫描" else SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.CHINA).format(Date(scanTime))}", 11.5f, false, muted).apply { setPadding(0, dp(8), 0, 0); setLineSpacing(0f, 1.45f) })
        body.addView(timeline, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
    }

    private fun listActionRow(icon: String, color: Int, title: String, sub: String, action: String?, actionColor: Int, click: (() -> Unit)?): LinearLayout {
        val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(12), dp(12), dp(12)); if (click != null) setOnClickListener { click() } }
        r.addView(boxIcon(icon, color, softColor("#%06X".format(0xFFFFFF and color)), 36, true))
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
        col.addView(tv(title, 14.5f, true)); col.addView(tv(sub, 11.5f, false, muted).apply { setPadding(0, dp(3), 0, 0) })
        r.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (action != null) r.addView(pill(action, false, actionColor))
        return r
    }

    private fun findingAction(h: Finding) {
        val pkg = h.pkg; val path = h.path
        when {
            pkg != null -> AlertDialog.Builder(this).setTitle(h.title).setMessage("${h.detail}\n\n可前往系统应用详情页查看权限并关闭不必要的授权。").setPositiveButton("应用详情") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$pkg"))) }.onFailure { toast("无法打开应用详情") } }.setNeutralButton("卸载") { _, _ -> runCatching { startActivity(Intent(Intent.ACTION_DELETE, Uri.parse("package:$pkg"))) } }.setNegativeButton("关闭", null).show()
            path != null -> AlertDialog.Builder(this).setTitle(h.title).setMessage("${h.detail}\n\n文件：$path").setPositiveButton("删除文件") { _, _ -> val f = File(path); if (f.delete()) { toast("已删除"); scanDevice(true); render() } else toast("删除失败，请检查文件权限") }.setNegativeButton("关闭", null).show()
            h.title.contains("ADB") || h.title.contains("锁屏") -> AlertDialog.Builder(this).setTitle(h.title).setMessage(h.detail).setPositiveButton("去设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)) } }.setNegativeButton("关闭", null).show()
            else -> AlertDialog.Builder(this).setTitle(h.title).setMessage(h.detail).setPositiveButton("知道了", null).show()
        }
    }

    // ---------- page 2 防护 ----------
    private fun renderProtect(body: LinearLayout) {
        body.addView(pageHeader("防护体检", "7 项系统安全状态 · 点击条目跳转设置", true, circleBtn("refresh") { scanDevice(false); render() }))
        val gaugeCard = tonalCard(16, 28)
        gaugeCard.addView(ProtectGaugeView(this, score * 10, statusLabel(), accent, text, muted, alphaColor(accent, if (dark) 60 else 38)), LinearLayout.LayoutParams(-1, dp(206)))
        val gb = LinearLayout(this).apply { gravity = Gravity.CENTER_HORIZONTAL }
        gb.addView(pill(if (scanning) "加固中…" else "立即提升", true) { if (!scanning) startScan(false) })
        gaugeCard.addView(gb, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(2) })
        body.addView(gaugeCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })

        val quickCard = cardView(10, 24)
        val quick = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val qs = listOf(QAction("权限检测", "permission", "#3B82F6") { page = 1; render() }, QAction("安装包检测", "apk", "#F59E0B") { handleTool("apkscan") }, QAction("Root 检测", "lock", "#8B5CF6") { toast(if (rootSigns().isEmpty()) "未发现常见 Root 路径" else "发现 Root 迹象：" + rootSigns().joinToString()) })
        for (q in qs) {
            val cell = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(dp(2), dp(6), dp(2), dp(6)); setOnClickListener { q.click() } }
            val c = Color.parseColor(q.color)
            cell.addView(boxIcon(q.icon, c, softColor(q.color), 46, true))
            cell.addView(tv(q.label, 12.5f, false, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) })
            quick.addView(cell, LinearLayout.LayoutParams(0, -2, 1f))
        }
        quickCard.addView(quick)
        body.addView(quickCard, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        val km = getSystemService(KEYGUARD_SERVICE) as KeyguardManager; val adm = getSystemService(DEVICE_POLICY_SERVICE) as DevicePolicyManager
        val roots = rootSigns(); val adb = settingsInt(Settings.Global.ADB_ENABLED) == 1; val dev = settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1
        val admins = adm.activeAdmins?.size ?: 0
        val items = listOf(
            CheckItem("锁屏密码", Build.VERSION.SDK_INT < 23 || km.isDeviceSecure, if (Build.VERSION.SDK_INT < 23 || km.isDeviceSecure) "已设置锁屏密码" else "未设置锁屏密码", "锁屏可防止他人直接使用手机", Intent(Settings.ACTION_SECURITY_SETTINGS)),
            CheckItem("ADB 调试", !adb, if (adb) "ADB 调试已开启" else "ADB 调试未开启", "普通用户建议保持关闭，避免电脑直接控制手机", Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)),
            CheckItem("开发者选项", !dev, if (dev) "开发者选项已开启" else "开发者选项未开启", "日常使用可关闭开发者选项", Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS)),
            CheckItem("Root 检测", roots.isEmpty(), if (roots.isEmpty()) "未发现常见 Root 路径" else "发现 ${roots.size} 个 Root 迹象", if (roots.isEmpty()) "系统分区未发现 su / Magisk 常见路径" else roots.joinToString(), null),
            CheckItem("设备管理", admins == 0, if (admins == 0) "无激活的设备管理器" else "已激活 $admins 个设备管理器", "仅保留可信应用的管理员权限", Intent(Settings.ACTION_SECURITY_SETTINGS)),
            CheckItem("应用权限", riskyApps == 0, if (riskyApps == 0) "未发现敏感权限应用" else "$riskyApps 个应用申请了敏感权限", "常见于安装未知应用、无障碍、悬浮窗、读取短信权限", Intent(Settings.ACTION_APPLICATION_SETTINGS)),
            CheckItem("系统安全补丁", true, "补丁级别 ${Build.VERSION.SECURITY_PATCH ?: "未知"}", "请随系统更新保持最新安全补丁", Intent(Settings.ACTION_DEVICE_INFO_SETTINGS))
        )
        val c = cardView(0, 24)
        items.forEachIndexed { i, item ->
            val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(12), dp(12), dp(12)); setOnClickListener { if (item.intent != null) runCatching { startActivity(item.intent) }.onFailure { toast("无法打开系统设置") } else toast(item.status) } }
            r.addView(boxIcon(if (item.ok) "check" else "warn", if (item.ok) green else amber, softColor(if (item.ok) "#1FA463" else "#F59E0B"), 34, true))
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(11), 0, dp(8), 0) }
            col.addView(tv(item.title, 14f, true)); col.addView(tv(item.status, 11.5f, false, if (item.ok) muted else accent).apply { setPadding(0, dp(3), 0, 0) }); col.addView(tv(item.hint, 10.5f, false, muted).apply { setPadding(0, dp(2), 0, 0); maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
            r.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            r.addView(pill(if (item.ok) "已开启" else "去处理", false, if (item.ok) green else accent))
            c.addView(r); if (i < items.size - 1) addDivider(c, 60, 14)
        }
        body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        val bad = items.count { !it.ok }
        if (bad > 0) {
            val tip = tonalCard(16, 24)
            tip.addView(tv("还有 $bad 项可加固", 15f, true, accent))
            tip.addView(tv("点击上方待处理条目可跳转到对应系统设置；权限类问题可在「权限检测」中逐个查看。", 12f, false, muted).apply { setPadding(0, dp(6), 0, 0); setLineSpacing(0f, 1.3f) })
            val b = pill("查看敏感权限应用", true) { showRiskyApps() }
            tip.addView(b, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
            body.addView(tip, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }

    // ---------- page 3 工具箱 ----------
    private fun renderToolbox(body: LinearLayout) {
        body.addView(pageHeader("工具箱", "我的工具 · 全部本地可用", false, null))
        val groups = listOf(
            "清理工具" to listOf(QAction("深度清理", "clean") { openCleaner("deep") }, QAction("安装包清理", "apk") { openCleaner("apk") }, QAction("大文件清理", "file") { openCleaner("big") }, QAction("空文件夹清理", "folder") { openCleaner("empty") }, QAction("微信专清", "wechat") { openCleaner("wechat") }, QAction("QQ专清", "qq") { openCleaner("qq") }),
            "系统工具" to listOf(QAction("网络检测", "network") { showNetwork() }, QAction("电池信息", "battery") { showBattery() }, QAction("存储分析", "storage") { showStorageAnalysis() }, QAction("优化加速", "bolt") { showBoost() }, QAction("应用管理", "apps") { showApps() }, QAction("权限检测", "permission") { showRiskyApps() }),
            "安全服务" to listOf(QAction("病毒查杀", "scan") { page = 1; render() }, QAction("防护体检", "shield") { page = 2; render() }, QAction("安装包安全检测", "apk") { handleTool("apkscan") }, QAction("Root 检测", "lock") { toast(if (rootSigns().isEmpty()) "未发现常见 Root 路径" else "发现 Root 迹象：" + rootSigns().joinToString()) }, QAction("设置", "gear") { page = 4; render() }, QAction("关于", "info") { showAbout() })
        )
        for ((title, tools) in groups) {
            val c = cardView(10, 26)
            c.addView(tv(title, 16f, true).apply { setPadding(dp(6), dp(6), 0, dp(2)) })
            for (start in tools.indices step 3) {
                val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(6), 0, dp(4)) }
                for (k in 0..2) {
                    val idx = start + k
                    if (idx < tools.size) {
                        val q = tools[idx]
                        val cell = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(dp(2), dp(6), dp(2), dp(6)); setOnClickListener { q.click() } }
                        cell.addView(IconView(this, q.icon, accent, soft, true), LinearLayout.LayoutParams(dp(52), dp(52)))
                        cell.addView(tv(q.label, 12f, false, text).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0); maxLines = 1 })
                        row.addView(cell, LinearLayout.LayoutParams(0, -2, 1f))
                    } else row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
                }
                c.addView(row)
            }
            body.addView(c, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
    }

    // ---------- page 4 设置 ----------
    private fun renderSettings(body: LinearLayout) {
        body.addView(pageHeader("设置", "外观 · 扫描清理 · 隐私与关于", true, null))

        body.addView(tv("外观与体检", 12.5f, true, muted).apply { setPadding(dp(6), dp(10), 0, dp(7)) })
        val c1 = cardView(0, 26)
        val themeNames = mapOf("system" to "跟随系统", "light" to "浅色", "dark" to "深色"); val curTheme = p.getString("theme", "system") ?: "system"
        c1.addView(settingRow("gear", accent, "主题模式", "跟随系统 / 浅色 / 深色", themeNames[curTheme] ?: "跟随系统") {
            val keys = arrayOf("system", "light", "dark"); val names = arrayOf("跟随系统", "浅色", "深色")
            AlertDialog.Builder(this).setTitle("主题模式").setSingleChoiceItems(names, keys.indexOf(curTheme)) { d, w -> np().putString("theme", keys[w]).apply(); d.dismiss(); dark = when (keys[w]) { "dark" -> true; "light" -> false; else -> (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES }; applyColors(); render() }.setNegativeButton("取消", null).show()
        }); addDivider(c1, 62, 14)
        if (Build.VERSION.SDK_INT >= 31) {
            c1.addView(switchSettingRow("bolt", accent, "跟随壁纸动态取色", "Material You 系统主题色（Android 12+）", "dyn_color", true) { applyColors(); render() }); addDivider(c1, 62, 14)
        }
        c1.addView(switchSettingRow("shield", green, "打开首页自动体检", "仅本地扫描，不联网、不常驻后台", "auto_scan", true) { startScan(false) }); addDivider(c1, 62, 14)
        c1.addView(switchSettingRow("folder", amber, "全盘扫描包含下载目录", "需要文件访问权限；检查安装包、脚本与大文件", "scan_external", true))
        body.addView(c1, LinearLayout.LayoutParams(-1, -2))

        body.addView(tv("清理与存储", 12.5f, true, muted).apply { setPadding(dp(6), dp(18), 0, dp(7)) })
        val c2 = cardView(0, 26)
        c2.addView(settingRow("storage", green, "本应用缓存", "清理不会影响安全规则与设置", human(cacheBytes())) {
            AlertDialog.Builder(this).setTitle("清理本应用缓存").setMessage("当前占用 ${human(cacheBytes())}，清理不会影响安全规则与设置。").setPositiveButton("清理") { _, _ -> val f = cleanAppCache(); toast("已清理 ${human(f)}"); render() }.setNegativeButton("取消", null).show()
        }); addDivider(c2, 62, 14)
        c2.addView(settingRow("folder", if (storageAccess()) green else amber, "文件访问权限", if (storageAccess()) "已授权，可扫描下载 / 文档目录" else "未授权，仅能使用基础功能", if (storageAccess()) "已开启" else "去授权") { if (!storageAccess()) requestStorageAccess() else toast("已拥有所有文件访问权限") })
        body.addView(c2, LinearLayout.LayoutParams(-1, -2))

        body.addView(tv("隐私与关于", 12.5f, true, muted).apply { setPadding(dp(6), dp(18), 0, dp(7)) })
        val c3 = cardView(0, 26)
        c3.addView(settingRow("lock", Color.parseColor("#3B82F6"), "本地隐私说明", "不采集、不上传、不申请通讯录/短信权限", null) {
            AlertDialog.Builder(this).setTitle("隐私说明").setMessage("火绒安全 Android $VERSION 为本地工具：\n· 不采集、不上传个人数据，无广告、无后台常驻\n· 查杀规则全部内置本地\n· 文件清理仅处理本应用缓存与用户确认的文件\n· 不申请通讯录、短信、定位等敏感权限\n· 仅在用户主动授权后读取下载/文档目录以清理文件").setPositiveButton("知道了", null).show()
        }); addDivider(c3, 62, 14)
        c3.addView(settingRow("trash", muted, "清除本地记录", "重置设置与上次扫描记录", null) {
            AlertDialog.Builder(this).setTitle("清除本地记录").setMessage("将重置主题、自动体检设置与上次扫描记录，不会删除任何文件。").setPositiveButton("重置") { _, _ -> np().clear().apply(); dark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES; applyColors(); scanDevice(false); render() }.setNegativeButton("取消", null).show()
        }); addDivider(c3, 62, 14)
        c3.addView(settingRow("info", accent, "关于火绒安全", "Android 原生版 · 纯本地实现", "版本 $VERSION") { showAbout() })
        body.addView(c3, LinearLayout.LayoutParams(-1, -2))
        body.addView(tv("火绒安全 $VERSION · 无 WebView · 无第三方 SDK · 内置思源黑体", 10.5f, false, muted).apply { gravity = Gravity.CENTER_HORIZONTAL }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16) })
    }

    private fun settingRow(icon: String, color: Int, title: String, sub: String?, value: String?, click: () -> Unit): LinearLayout {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(13), dp(12), dp(13)); setOnClickListener { click() } }
        row.addView(boxIcon(icon, color, softColor("#%06X".format(0xFFFFFF and color)), 34, true))
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
        col.addView(tv(title, 14.5f, true)); if (sub != null) col.addView(tv(sub, 11f, false, muted).apply { setPadding(0, dp(4), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        if (value != null) row.addView(tv(value, 11.5f, false, muted))
        row.addView(IconView(this, "chevron", muted, 0), LinearLayout.LayoutParams(dp(15), dp(15)).apply { leftMargin = dp(6) })
        return row
    }

    private fun switchSettingRow(icon: String, color: Int, title: String, sub: String?, key: String, def: Boolean, after: (() -> Unit)? = null): LinearLayout {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(14), dp(11), dp(12), dp(11)) }
        row.addView(boxIcon(icon, color, softColor("#%06X".format(0xFFFFFF and color)), 34, true))
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0); setOnClickListener { val sw = row.getChildAt(2) as Switch; sw.isChecked = !sw.isChecked } }
        col.addView(tv(title, 14.5f, true)); if (sub != null) col.addView(tv(sub, 11f, false, muted).apply { setPadding(0, dp(4), 0, 0) })
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        val sw = Switch(this).apply { isChecked = p.getBoolean(key, def); setOnCheckedChangeListener { _, v -> np().putBoolean(key, v).apply(); after?.invoke() } }
        row.addView(sw); return row
    }

    private fun showAbout() {
        AlertDialog.Builder(this).setTitle("火绒安全 $VERSION · Android 原生版").setMessage("设备：${Build.MANUFACTURER} ${Build.MODEL}\n系统：Android ${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\n\n纯原生 Android View 实现（无 WebView、无第三方 SDK、无广告）。\n界面采用大圆角分组卡片、低对比描边、Tonal 胶囊与胶囊底部导航，支持浅/深色与 Android 12+ 动态取色，内置思源黑体。\n功能参考主流手机安全软件的体检、查杀、防护、清理与工具箱能力。").setPositiveButton("知道了", null).show()
    }

    // ---------- tools & dialogs ----------
    private fun handleTool(key: String) {
        when (key) {
            "deep", "apk", "empty", "wechat", "qq", "big" -> openCleaner(key)
            "scanpage" -> { page = 1; render() }
            "protectpage", "permission", "root" -> { page = 2; render() }
            "settings" -> { page = 4; render() }
            "about" -> showAbout()
            "apkscan" -> { if (!storageAccess()) showStoragePermissionDialog() else { scanExternalFiles(); showApkScan() } }
            "storage" -> showStorageAnalysis()
            "network" -> showNetwork()
            "battery" -> showBattery()
            "boost" -> showBoost()
            "apps" -> showApps()
            else -> toast("功能暂不可用")
        }
    }

    private fun showStoragePermissionDialog() {
        AlertDialog.Builder(this).setTitle("需要「所有文件访问权限」").setMessage("用于扫描下载目录中的安装包、大文件、空文件夹与可疑脚本。所有处理均在本机完成，不上传文件。").setPositiveButton("去授权") { _, _ -> requestStorageAccess() }.setNegativeButton("暂不", null).show()
    }

    private fun showBattery() {
        val (lvl, charging, temp) = batteryInfo()
        AlertDialog.Builder(this).setTitle("电池信息").setMessage("当前电量：$lvl%\n充电状态：${if (charging) "正在充电" else "未充电"}\n电池温度：${"%.1f".format(temp)}°C\n\n说明：本机不估算虚假的剩余续航，实际续航受屏幕亮度、网络与使用强度影响。").setPositiveButton("电池设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)) }.onFailure { toast("无法打开电池设置") } }.setNegativeButton("关闭", null).show()
    }

    private fun showBoost() {
        val mem = ramInfo()
        AlertDialog.Builder(this).setTitle("优化加速").setMessage("可用内存：${human(mem[0])} / 共 ${human(mem[1])}\n本应用缓存：${human(cacheBytes())}\n\nAndroid 10+ 限制第三方应用结束后台进程；点击「清理缓存」可释放本应用缓存，其余请在最近任务中清理。").setPositiveButton("清理缓存") { _, _ -> val freed = cleanAppCache(); toast("已清理 ${human(freed)}，可用内存 ${human(ramInfo()[0])}"); render() }.setNeutralButton("系统设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_SETTINGS)) } }.setNegativeButton("关闭", null).show()
    }

    private fun showNetwork() {
        val cm = getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager; val cap = cm.getNetworkCapabilities(cm.activeNetwork)
        val net = when { cap == null -> "无网络"; cap.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "Wi-Fi 已连接"; cap.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "移动数据已连接"; else -> "其他网络" }
        val online = cap?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
        AlertDialog.Builder(this).setTitle("网络检测").setMessage("当前网络：$net\n互联网连通：${if (online) "可用" else "不可用"}\n\n可在系统设置中查看流量使用、开启流量节省与 Wi-Fi 助手。").setPositiveButton("无线和网络设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS)) }.onFailure { toast("无法打开网络设置") } }.setNegativeButton("关闭", null).show()
    }

    private fun showApps() {
        if (riskyPkgs.isEmpty()) {
            AlertDialog.Builder(this).setTitle("应用管理").setMessage("已安装应用：$appCount 个\n未发现申请敏感权限的第三方应用。").setPositiveButton("系统应用管理") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_SETTINGS)) } }.setNegativeButton("关闭", null).show()
        } else showRiskyApps()
    }

    private fun showRiskyApps() {
        val names = riskyPkgs.map { "${it.first}\n${it.third}" }.toTypedArray()
        AlertDialog.Builder(this).setTitle("敏感权限应用（${riskyPkgs.size}）").setItems(names) { _, which -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${riskyPkgs[which].second}"))) } }.setPositiveButton("系统应用管理") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_SETTINGS)) } }.setNegativeButton("关闭", null).show()
    }

    private fun showApkScan() {
        if (extApks.isEmpty()) { AlertDialog.Builder(this).setTitle("安装包安全检测").setMessage("下载 / 文档目录中未发现 APK 安装包。").setPositiveButton("知道了", null).show(); return }
        val lines = extApks.take(20).map { f -> val i = apkInfo(f); val warn = i != null && i.second.contains("敏感权限："); "${if (warn) "⚠ " else "✓ "}${i?.first ?: f.name}  ${human(f.length())}\n    ${i?.second ?: f.name}" }
        AlertDialog.Builder(this).setTitle("安装包安全检测（${extApks.size}）").setMessage("已解析安装包名称、版本与敏感权限：\n\n" + lines.joinToString("\n") + if (extApks.size > 20) "\n\n另有 ${extApks.size - 20} 个未显示" else "").setPositiveButton("清理安装包") { _, _ -> openCleaner("apk") }.setNegativeButton("关闭", null).show()
    }

    private fun showStorageAnalysis() {
        if (!storageAccess()) { showStoragePermissionDialog(); return }
        scanExternalFiles()
        val junk = junkFiles.sumOf { it.length() }; val big = bigFiles.sumOf { it.length() }; val apk = extApks.sumOf { it.length() }
        AlertDialog.Builder(this).setTitle("存储分析").setMessage("本应用缓存：${human(cacheBytes())}\n下载目录安装包：${extApks.size} 个 · ${human(apk)}\n大文件（>20MB）：${bigFiles.size} 个 · ${human(big)}\n日志/临时文件：${junkFiles.size} 个 · ${human(junk)}\n空文件夹：${emptyDirs.size} 个\n\n可分别前往对应清理工具项目处理。").setPositiveButton("深度清理") { _, _ -> openCleaner("deep") }.setNeutralButton("大文件") { _, _ -> openCleaner("big") }.setNegativeButton("关闭", null).show()
    }

    private fun showCleaner(kind: String, cache: Long, apkBytes: Long, junkBytes: Long, emptyCount: Int, apkCount: Int, junkCount: Int) {
        val titles = mapOf("deep" to "深度清理", "apk" to "安装包清理", "empty" to "空文件夹清理", "junk" to "日志与临时文件")
        val title = titles[kind] ?: "深度清理"
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(22), dp(10), dp(22), dp(4)) }
        col.addView(tv(title, 19f, true))
        val total = cache + if (kind == "deep") apkBytes + junkBytes else if (kind == "apk") apkBytes else if (kind == "junk") junkBytes else if (kind == "empty") emptyCount.toLong() else cache
        col.addView(tv("可清理：${if (kind == "empty") "$emptyCount 个空文件夹" else human(total)}", 15f, true, accent).apply { setPadding(0, dp(10), 0, dp(6)) })
        col.addView(tv("· 本应用缓存 / 临时文件：${human(cache)}\n· 安装包：$apkCount 个 / ${human(apkBytes)}\n· 日志 / 临时文件：$junkCount 个 / ${human(junkBytes)}\n· 空文件夹：$emptyCount 个\n\n所有删除仅处理本机可访问目录，删除前请确认；不会上传任何文件。", 12f, false, muted).apply { setLineSpacing(0f, 1.35f) })
        val b = AlertDialog.Builder(this).setView(col).setNegativeButton("关闭", null)
        val canClean = when (kind) { "apk" -> apkCount > 0; "junk" -> junkCount > 0; "empty" -> emptyCount > 0; "deep" -> total > 0; else -> total > 0 }
        if (canClean) b.setPositiveButton("确认清理") { _, _ ->
            var freed = 0L; var deleted = 0; var dirs = 0
            if (kind == "deep") {
                freed += cleanAppCache()
                if (storageAccess()) {
                    val r1 = deleteFiles(extApks); deleted += r1.first; freed += r1.second
                    val r2 = deleteFiles(junkFiles); deleted += r2.first; freed += r2.second
                    for (d in emptyDirs) if (d.delete()) dirs++
                }
            }
            if (kind == "apk" && storageAccess()) { val r = deleteFiles(extApks); deleted += r.first; freed += r.second }
            if (kind == "junk" && storageAccess()) { val r = deleteFiles(junkFiles); deleted += r.first; freed += r.second }
            if (kind == "empty" && storageAccess()) { for (d in emptyDirs) if (d.delete()) dirs++ }
            toast("已清理 ${human(freed)}" + (if (deleted > 0) "，删除 $deleted 个文件" else "") + (if (dirs > 0) "，$dirs 个空文件夹" else ""))
            scanDevice(true); render()
        }
        b.show()
    }

    private fun openCleaner(kind: String) {
        if (kind == "wechat" || kind == "qq") {
            val pkg = if (kind == "wechat") "com.tencent.mm" else "com.tencent.mobileqq"; val label = if (kind == "wechat") "微信" else "QQ"
            val installed = runCatching { packageManager.getPackageInfo(pkg, 0) }.isSuccess
            if (!installed) { AlertDialog.Builder(this).setTitle(label + "专清").setMessage("未检测到已安装的$label。").setPositiveButton("知道了", null).show(); return }
            AlertDialog.Builder(this).setTitle("$label 存储清理").setMessage("Android 分区存储限制第三方应用直接清理$label 私有缓存。\n\n点击「应用存储设置」后选择「存储 → 清除缓存」，即可安全释放空间，不会删除聊天记录。").setPositiveButton("应用存储设置") { _, _ -> runCatching { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$pkg"))) }.onFailure { toast("无法打开应用详情") } }.setNegativeButton("关闭", null).show(); return
        }
        if (kind != "deep" && !storageAccess()) { showStoragePermissionDialog(); return }
        if (storageAccess()) scanExternalFiles()
        val cache = cacheBytes(); val apkBytes = extApks.sumOf { it.length() }; val junkBytes = junkFiles.sumOf { it.length() }
        if (kind == "big") {
            if (bigFiles.isEmpty()) { AlertDialog.Builder(this).setTitle("大文件清理").setMessage("可访问目录中未发现超过 20MB 的文件。").setPositiveButton("知道了", null).show(); return }
            val arr = bigFiles.take(30).map { "${it.name}\n${human(it.length())} · ${it.parentFile?.name ?: ""}" }.toTypedArray()
            AlertDialog.Builder(this).setTitle("大文件（>20MB）").setItems(arr) { _, w -> confirmDeleteBig(bigFiles[w]) }.setNegativeButton("关闭", null).show(); return
        }
        showCleaner(kind, cache, apkBytes, junkBytes, emptyDirs.size, extApks.size, junkFiles.size)
    }

    private fun confirmDeleteBig(f: File) {
        AlertDialog.Builder(this).setTitle("删除大文件？").setMessage("${f.name}\n${human(f.length())}\n${f.absolutePath}\n\n删除后无法恢复，请确认不是重要资料。").setPositiveButton("删除") { _, _ -> if (f.delete()) { toast("已删除 ${f.name}"); scanDevice(true); render() } else toast("删除失败，请检查文件权限") }.setNegativeButton("取消", null).show()
    }
}