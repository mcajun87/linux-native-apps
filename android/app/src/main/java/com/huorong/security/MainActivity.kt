package com.huorong.security
import android.app.KeyguardManager

import android.app.Activity
import android.app.admin.DevicePolicyManager
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.*
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.widget.*
import java.io.File

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private var tab = 0
    private val accent = 0xFFFF6A00.toInt()
    private val tabs = listOf("首页", "病毒查杀", "防护体检", "安全工具", "关于")
    private var lastStatus = "尚未扫描"
    private var lastHits = ArrayList<String>()
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = getSharedPreferences("huorong_native", 0).getInt("tab", 0)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFFF6F3EE.toInt()); setPadding(dp(14), dp(16), dp(14), dp(10)) }
        val header = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        header.addView(txt("盾", 15f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(accent, 10); setPadding(dp(9), dp(6), dp(9), dp(6)) })
        header.addView(txt(" 火绒安全", 20f, 0xFF182236.toInt(), true), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        header.addView(txt("刷新", 12f, accent, true).apply { background = round(0xFFFFE8D6.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(header); root.addView(txt("火绒安全 Android 原生版 2.0.0 · 本地安全工具", 11f, 0xFF64728C.toInt()).apply { setPadding(0, dp(3), 0, dp(10)) })
        root.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(10)) }.also { row ->
            for ((i, t) in tabs.withIndex()) { val c = txt(t, 12f, if (i == tab) accent else 0xFF4C5A73.toInt(), i == tab).apply { background = round(if (i == tab) 0xFFFFE0C8.toInt() else 0xFFEDE8E0.toInt(), 16); setPadding(dp(13), dp(8), dp(13), dp(8)); setOnClickListener { getSharedPreferences("huorong_native", 0).edit().putInt("tab", i).apply(); recreate() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT); if (i > 0) lp.setMargins(dp(7), 0, 0, 0); row.addView(c, lp) }
        }) })
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) })
        setContentView(root); build()
    }
    private fun card(title: String, body: String, actionText: String? = null, action: (() -> Unit)? = null) {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(Color.WHITE, 22) }
        c.addView(txt(title, 15f, 0xFF182236.toInt(), true)); c.addView(txt(body, 12.5f, 0xFF4C5A73.toInt()).apply { setPadding(0, dp(8), 0, 0); setLineSpacing(0f, 1.22f); setTextIsSelectable(true) })
        if (actionText != null && action != null) { val b = txt(actionText, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(accent, 14); setOnClickListener { action() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(10); c.addView(b, lp) }
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(12); content.addView(c, lp)
    }
    private fun rootSigns(): List<String> { val p = listOf("/system/bin/su", "/system/xbin/su", "/sbin/su", "/data/local/bin/su", "/system/sd/xbin/su", "/system/app/Superuser.apk", "/data/adb/magisk"); return p.filter { File(it).exists() } }
    private fun settingsInt(s: String): Int = try { Settings.Global.getInt(contentResolver, s, 0) } catch (_: Throwable) { 0 }
    private fun checkText(): String {
        val km = getSystemService(KEYGUARD_SERVICE) as KeyguardManager
        val adm = getSystemService(DEVICE_POLICY_SERVICE) as DevicePolicyManager
        val root = rootSigns()
        val admins = adm.activeAdmins?.size ?: 0
        return "锁屏密码：${if (Build.VERSION.SDK_INT >= 23 && km.isDeviceSecure) "已设置" else "未设置或不可检测"}\nADB 调试：${if (settingsInt(Settings.Global.ADB_ENABLED) == 1) "已开启（建议关闭）" else "未开启"}\n开发者选项：${if (settingsInt(Settings.Global.DEVELOPMENT_SETTINGS_ENABLED) == 1) "已开启" else "未开启"}\nRoot 迹象：${if (root.isEmpty()) "未发现常见 su/Magisk 路径" else root.joinToString()}\n设备管理：${if (admins == 0) "无激活的设备管理器" else "已激活 $admins 个"}"
    }
    private fun scan(): String {
        val hits = ArrayList<String>()
        val pm = packageManager
        var appCount = 0
        try { for (p in pm.getInstalledPackages(android.content.pm.PackageManager.GET_PERMISSIONS)) { appCount++; val perms = p.requestedPermissions?.toSet() ?: emptySet(); val risky = ArrayList<String>(); if (perms.contains("android.permission.REQUEST_INSTALL_PACKAGES")) risky.add("安装未知应用"); if (perms.contains("android.permission.BIND_ACCESSIBILITY_SERVICE")) risky.add("无障碍服务"); if (perms.contains("android.permission.SYSTEM_ALERT_WINDOW")) risky.add("悬浮窗"); if (risky.isNotEmpty() && p.applicationInfo?.let { it.flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM == 0 } == true) hits.add("${p.applicationInfo?.loadLabel(pm)}（${p.packageName}）：${risky.joinToString("/")}") } } catch (_: Throwable) {}
        var files = 0
        try { val dirs = listOf(File(Environment.getExternalStorageDirectory(), "Download"), File(Environment.getExternalStorageDirectory(), "Documents")); for (d in dirs) d.listFiles()?.take(300)?.forEach { f -> if (f.isFile) { files++; val n = f.name.lowercase(); if ((n.endsWith(".apk") && (n.contains(".jpg.") || n.contains(".pdf.") || n.contains(".doc."))) || n.endsWith(".scr") || n.endsWith(".pif") || n.endsWith(".hta")) hits.add("可疑文件：${f.absolutePath}"); else if (f.length() in 1..500000 && (n.endsWith(".txt") || n.endsWith(".js") || n.endsWith(".vbs"))) { try { val s = f.readText().lowercase(); if (s.contains("powershell") && s.contains("-enc") || s.contains("mshta ")) hits.add("脚本启发式：${f.absolutePath}") } catch (_: Throwable) {} } } } } catch (_: Throwable) {}
        lastHits = hits; lastStatus = "检查已安装应用 $appCount 个，外部目录文件 $files 个，发现 ${hits.size} 项；未扫描目录受 Android 分区存储限制时仅统计可访问文件"
        return lastStatus
    }
    private fun build() {
        when (tab) {
            0 -> { card("电脑很安全（本地体检）", "已安装安全防护：无\n病毒库：内置启发式规则\n状态：$lastStatus"); card("防护体检", checkText()); card("病毒查杀", "点击快速查杀：扫描已安装应用的高危权限与下载目录可疑文件名/脚本。", "快速查杀") { scan(); build() } }
            1 -> { card("病毒查杀", if (lastHits.isEmpty()) "$lastStatus\n\n未发现可疑项。" else "$lastStatus\n\n" + lastHits.take(30).joinToString("\n")); card("说明", "本端为原生 Android 本地安全工具，不提供常驻后台实时监控或云查杀；包信息受 Android 11+ 包可见性策略影响，文件访问受分区存储限制，结果以实际可读取范围为准。") }
            2 -> { card("安全状态", checkText()); card("可操作项", "可跳转系统设置关闭 ADB/开发者选项或设置锁屏密码；本应用不会自行修改系统安全设置。", "打开安全设置") { startActivity(Intent(Settings.ACTION_SECURITY_SETTINGS)) } }
            3 -> { card("系统设置入口", "以下入口均跳转 Android 系统原生设置页面。"); for ((n, a) in listOf("安全设置" to Settings.ACTION_SECURITY_SETTINGS, "设备管理" to Settings.ACTION_SECURITY_SETTINGS, "应用设置" to Settings.ACTION_APPLICATION_SETTINGS)) { card(n, "跳转系统 $n 页面", "打开") { try { startActivity(Intent(a)) } catch (_: Throwable) {} } }; card("本应用信息", "包名：$packageName\n签名：本机发布签名", "查看应用信息") { try { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))) } catch (_: Throwable) {} } }
            else -> { card("火绒安全软件 2.0.0 · Android 原生版", "设备：${Build.MANUFACTURER} ${Build.MODEL}\nAndroid：${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\n\n基于原生 Android View 实现（无 WebView/网页壳），提供安全总览、高危权限与下载目录启发式查杀、防护体检及系统设置入口。与 Windows 火绒内核查杀不同，本端仅为用户态本地安全工具。") }
        }
    }
}
