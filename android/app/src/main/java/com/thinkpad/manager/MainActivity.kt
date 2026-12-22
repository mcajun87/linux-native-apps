package com.thinkpad.manager

import android.app.Activity
import android.app.ActivityManager
import android.content.Intent
import android.content.IntentFilter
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
import java.util.Locale

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private var tab = 0
    private val accent = 0xFF0A66FF.toInt()
    private val tabs = listOf("首页", "电池养护", "散热与性能", "硬件信息", "启动项")
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = getSharedPreferences("thinkpad_native", 0).getInt("tab", 0)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFFF5F7FB.toInt()); setPadding(dp(14), dp(16), dp(14), dp(10)) }
        val header = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val logo = txt("TP", 15f, Color.WHITE, true).apply { gravity = Gravity.CENTER; background = round(accent, 10); setPadding(dp(9), dp(6), dp(9), dp(6)) }
        header.addView(logo); val title = txt("  ThinkPad 电脑管家", 20f, 0xFF182236.toInt(), true); header.addView(title, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        header.addView(txt("刷新", 12f, accent, true).apply { background = round(0xFFE4EEFF.toInt(), 16); setPadding(dp(12), dp(7), dp(12), dp(7)); setOnClickListener { recreate() } })
        root.addView(header); root.addView(txt("Android 原生版 2.0.1 · 本地设备管理", 11f, 0xFF64728C.toInt()).apply { setPadding(0, dp(3), 0, dp(10)) })
        val chipRow = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, 0, 0, dp(10)) }.also { row ->
            for ((i, t) in tabs.withIndex()) { val c = txt(t, 12f, if (i == tab) accent else 0xFF4C5A73.toInt(), i == tab).apply { background = round(if (i == tab) 0xFFDCE9FF.toInt() else 0xFFEDF1F8.toInt(), 16); setPadding(dp(13), dp(8), dp(13), dp(8)); setOnClickListener { getSharedPreferences("thinkpad_native", 0).edit().putInt("tab", i).apply(); recreate() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT); if (i > 0) lp.setMargins(dp(7), 0, 0, 0); row.addView(c, lp) }
        }) }
        root.addView(chipRow)
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }; root.addView(ScrollView(this).apply { addView(content) })
        setContentView(root); build()
    }
    private fun card(title: String, body: String, actionText: String? = null, action: (() -> Unit)? = null) {
        val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(14), dp(16), dp(14)); background = round(Color.WHITE, 22) }
        c.addView(txt(title, 15f, 0xFF182236.toInt(), true)); c.addView(txt(body, 12.5f, 0xFF4C5A73.toInt()).apply { setPadding(0, dp(8), 0, 0); setLineSpacing(0f, 1.22f); setTextIsSelectable(true) })
        if (actionText != null && action != null) { val b = txt(actionText, 13f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(10), dp(9), dp(10), dp(9)); background = round(accent, 14); setOnClickListener { action() } }; val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(10); c.addView(b, lp) }
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(12); content.addView(c, lp)
    }
    private fun batteryIntent() = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
    private fun batteryText(): String {
        val bi = batteryIntent() ?: return "无法读取电池广播"
        val level = bi.getIntExtra(BatteryManager.EXTRA_LEVEL, -1); val scale = bi.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        val pct = if (level >= 0) level * 100 / scale else -1
        val status = when (bi.getIntExtra(BatteryManager.EXTRA_STATUS, -1)) { BatteryManager.BATTERY_STATUS_CHARGING -> "充电中"; BatteryManager.BATTERY_STATUS_FULL -> "已充满"; BatteryManager.BATTERY_STATUS_DISCHARGING -> "放电中"; BatteryManager.BATTERY_STATUS_NOT_CHARGING -> "未充电"; else -> "未知" }
        val plug = when (bi.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0)) { BatteryManager.BATTERY_PLUGGED_AC -> "AC 电源"; BatteryManager.BATTERY_PLUGGED_USB -> "USB"; BatteryManager.BATTERY_PLUGGED_WIRELESS -> "无线"; else -> "未接电源" }
        val temp = (bi.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10.0
        val volt = (bi.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0)
        val health = when (bi.getIntExtra(BatteryManager.EXTRA_HEALTH, -1)) { BatteryManager.BATTERY_HEALTH_GOOD -> "良好"; BatteryManager.BATTERY_HEALTH_OVERHEAT -> "过热"; BatteryManager.BATTERY_HEALTH_DEAD -> "损坏"; BatteryManager.BATTERY_HEALTH_COLD -> "过冷"; BatteryManager.BATTERY_HEALTH_OVER_VOLTAGE -> "过压"; else -> "未知" }
        val tech = bi.getStringExtra(BatteryManager.EXTRA_TECHNOLOGY) ?: "-"
        return "电量：${if (pct >= 0) "$pct%" else "不可用"}\n状态：$status · $plug\n温度：${String.format(Locale.US, "%.1f", temp)} ℃ · 电压：${volt} mV\n健康：$health · 技术：$tech"
    }
    private fun batterySaver(): String { val pm = getSystemService(POWER_SERVICE) as PowerManager; return if (pm.isPowerSaveMode) "省电模式：已开启（系统将限制后台与性能）" else "省电模式：未开启" }
    private fun thermalText(): String {
        val pm = getSystemService(POWER_SERVICE) as PowerManager
        if (Build.VERSION.SDK_INT >= 29) { val s = pm.currentThermalStatus; val n = when (s) { PowerManager.THERMAL_STATUS_NONE -> "正常"; PowerManager.THERMAL_STATUS_LIGHT -> "轻微"; PowerManager.THERMAL_STATUS_MODERATE -> "中等"; PowerManager.THERMAL_STATUS_SEVERE -> "严重"; PowerManager.THERMAL_STATUS_CRITICAL -> "临界"; PowerManager.THERMAL_STATUS_EMERGENCY -> "紧急"; PowerManager.THERMAL_STATUS_SHUTDOWN -> "关机"; else -> "未知" }; return "系统热状态：$n（ThermalStatus=$s）" }
        return "系统热状态：Android 10 以下无公开 API"
    }
    private fun cpuGovernor(): String { val f = File("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"); return if (f.canRead()) "当前 CPU governor：${f.readText().trim()}\n可用频率：${try { File("/sys/devices/system/cpu/cpu0/cpufreq/scaling_available_frequencies").readText().trim().take(120) } catch (_: Throwable) { "未知" }}" else "CPU governor：系统未开放读取（非 root）" }
    private fun hwText(): String {
        val act = getSystemService(ACTIVITY_SERVICE) as ActivityManager; val mi = ActivityManager.MemoryInfo(); act.getMemoryInfo(mi)
        val sf = StatFs(Environment.getDataDirectory().path); val total = sf.blockCountLong * sf.blockSizeLong; val avail = sf.availableBlocksLong * sf.blockSizeLong
        return "设备：${Build.MANUFACTURER} ${Build.MODEL}\n品牌/代号：${Build.BRAND} / ${Build.DEVICE}\nAndroid：${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）\nCPU：${Build.HARDWARE} · ${Build.SUPPORTED_ABIS.joinToString()} · ${Runtime.getRuntime().availableProcessors()} 核\n内存：总计 ${gb(mi.totalMem)} · 可用 ${gb(mi.availMem)}\n存储：总计 ${gb(total)} · 可用 ${gb(avail)}\n\n注意：本端在非 ThinkPad 安卓设备上仍可运行，但不具备 ThinkPad EC 电池阈值/风扇控制能力。"
    }
    private fun gb(b: Long) = String.format(Locale.US, "%.2f GB", b / 1073741824.0)
    private fun startupText(): String {
        val list = ArrayList<String>()
        try { val pi = packageManager.getInstalledPackages(0); for (p in pi) { if ((p.applicationInfo?.flags ?: 0) and android.content.pm.ApplicationInfo.FLAG_SYSTEM == 0) list.add(p.packageName) } } catch (_: Throwable) {}
        val prefs = getSharedPreferences("thinkpad_native", 0); val disabled = prefs.getStringSet("disabled", emptySet()) ?: emptySet()
        return "已安装第三方应用：${list.size} 个" + (if (list.isEmpty()) "（Android 11+ 包可见性限制，未展示列表）" else "\n" + list.take(20).joinToString("\n")) + "\n\n本端不提供后台自启动管理（Android 无公开 API 禁用其他应用启动项）。"
    }
    private fun build() {
        when (tab) {
            0 -> { card("Lenovo ThinkPad · 本地设备管理", "设备：${Build.MANUFACTURER} ${Build.MODEL}\n" + batterySaver() + "\n" + thermalText()); card("电池概览", batteryText(), "打开系统电池设置") { startActivity(Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)) }; card("硬件信息", hwText()) }
            1 -> { card("电池养护", batteryText() + "\n\n" + batterySaver(), "打开系统省电/电池设置") { startActivity(Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)) }; card("说明", "Android 端仅读取系统公开的电池广播信息并跳转系统电池设置；ThinkPad EC 充电上限（80%）需要笔记本 EC/驱动，本端未实现。") }
            2 -> { card("散热与性能", thermalText() + "\n\n" + cpuGovernor() + "\n\n" + batterySaver(), "打开系统省电设置") { startActivity(Intent(Settings.ACTION_BATTERY_SAVER_SETTINGS)) }; card("说明", "非 root 应用无法修改 CPU governor 或风扇转速；本端展示系统热状态、当前 governor 与省电模式，并可跳转系统设置。") }
            3 -> { card("硬件信息", hwText()); card("系统", "内核：${System.getProperty("os.version") ?: "-"}\n屏幕：${resources.displayMetrics.widthPixels}×${resources.displayMetrics.heightPixels} @ ${resources.displayMetrics.density}×\n语言：${Locale.getDefault()}") }
            else -> card("启动项", startupText())
        }
    }
}
