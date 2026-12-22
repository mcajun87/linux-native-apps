package com.toolbox.hub

import android.app.Activity
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.StatFs
import android.view.Gravity
import android.widget.*
import java.io.File
import java.util.Locale

class MainActivity : Activity() {
    private lateinit var content: LinearLayout
    private var tab = 0
    private var log = "选择上方工具并点击运行。图吧工具箱 CE Android 原生版（纯 framework 原生界面，无 WebView/Flutter）。"
    private val accent = 0xFF38BDF8.toInt()
    private val tabs = listOf("硬件信息", "性能跑分", "存储/电池", "工具目录")
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun font() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Throwable) { Typeface.DEFAULT }
    private fun bold() = try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Throwable) { Typeface.DEFAULT_BOLD }
    private fun round(c: Int, r: Int = 20) = GradientDrawable().apply { setColor(c); cornerRadius = dp(r).toFloat() }
    private fun txt(s: String, sz: Float, c: Int, b: Boolean = false) = TextView(this).apply { text = s; textSize = sz; setTextColor(c); typeface = if (b) bold() else font() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = getSharedPreferences("tb", 0).getInt("tab", 0)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF18191D.toInt()); setPadding(dp(16), dp(16), dp(16), dp(12)) }
        root.addView(txt("图吧工具箱 CE", 23f, 0xFFF2F5FA.toInt(), true))
        root.addView(txt("Android 原生版 3.0.0 · 硬件信息 / 性能跑分 / 存储电池 / 工具目录", 11f, 0xFF96A0AF.toInt()).apply { setPadding(0, dp(2), 0, dp(12)) })
        val tabRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for ((i, t) in tabs.withIndex()) {
            val b = txt(t, 12f, if (i == tab) Color.WHITE else 0xFFC8D0DC.toInt(), true).apply {
                gravity = Gravity.CENTER; setPadding(dp(6), dp(8), dp(6), dp(8))
                background = round(if (i == tab) 0xFF26465F.toInt() else 0xFF22242A.toInt(), 14)
                setOnClickListener { getSharedPreferences("tb", 0).edit().putInt("tab", i).apply(); recreate() }
            }
            val lp = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f); if (i > 0) lp.setMargins(dp(6), 0, 0, 0); tabRow.addView(b, lp)
        }
        root.addView(tabRow)
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(12), 0, 0) }
        root.addView(content, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.MATCH_PARENT))
        setContentView(ScrollView(this).apply { addView(root); setBackgroundColor(0xFF18191D.toInt()) })
        rebuild()
    }
    private fun rebuild() {
        content.removeAllViews()
        // rebuild tabs by recreating activity view is overkill; simply show action + log, tab buttons update via recreate-less state
        val actions = listOf("🔍 读取硬件信息", "▶ 运行 CPU 跑分", "📂 刷新存储与电池信息", "📋 生成工具目录")
        val run = txt(actions[tab], 14f, Color.WHITE, true).apply { gravity = Gravity.CENTER; setPadding(dp(12), dp(11), dp(12), dp(11)); background = round(accent, 16); setOnClickListener { log = when (tab) { 0 -> hwInfo(); 1 -> bench(); 2 -> storageBattery(); else -> catalog() }; rebuild() } }
        content.addView(run, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        val card = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(14), dp(14), dp(14)); background = round(0xFF22242A.toInt()) }
        val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT); lp.topMargin = dp(12)
        card.addView(txt(if (tab == 1) "性能跑分" else if (tab == 2) "存储与电池" else if (tab == 3) "目录摘要" else "硬件信息", 14f, 0xFFF2F5FA.toInt(), true))
        card.addView(txt(log, 12.5f, 0xFFD5DCE8.toInt()).apply { setLineSpacing(0f, 1.25f); setPadding(0, dp(8), 0, 0); setTextIsSelectable(true) })
        content.addView(card, lp)
    }
    private fun hwInfo(): String {
        val act = getSystemService(ACTIVITY_SERVICE) as android.app.ActivityManager
        val mi = android.app.ActivityManager.MemoryInfo(); act.getMemoryInfo(mi)
        val runtime = Runtime.getRuntime()
        return buildString {
            appendLine("设备：${Build.MANUFACTURER} ${Build.MODEL}")
            appendLine("品牌/代号：${Build.BRAND} / ${Build.DEVICE}")
            appendLine("Android：${Build.VERSION.RELEASE}（API ${Build.VERSION.SDK_INT}）")
            appendLine("系统版本：${Build.DISPLAY}")
            appendLine("CPU：${Build.HARDWARE} · ${Build.SUPPORTED_ABIS.joinToString()}")
            appendLine("可用核心：${runtime.availableProcessors()}")
            appendLine("内存总量：${gb(mi.totalMem)} · 可用 ${gb(mi.availMem)}")
            appendLine("Java 堆上限：${runtime.maxMemory() / 1048576} MB")
            append("内核：${System.getProperty("os.version") ?: "-"}")
        }
    }
    private fun gb(b: Long) = String.format(Locale.US, "%.2f GB", b / 1073741824.0)
    private fun bench(): String {
        val t = System.nanoTime(); var x = 0x9e3779b97f4a7c15UL; var i = 0UL
        while (i < 12_000_000UL) { x = x xor (i * 0xbf58476d1ce4e5b9UL); x = (x shl 13) or (x shr 51); x *= 0x94d049bb133111ebUL; x = x xor (x shr 31); i++ }
        val ms = (System.nanoTime() - t) / 1e6
        return "单线程整数混合基准：12,000,000 轮\n耗时：${String.format(Locale.US, "%.1f", ms)} ms\n得分：${String.format(Locale.US, "%.0f", 12_000_000.0 / ms * 1000.0)}（越高越好）\n校验值：${java.lang.Long.toHexString(x.toLong())}"
    }
    private fun storageBattery(): String {
        val d = Environment.getDataDirectory(); val sf = StatFs(d.path)
        val total = sf.blockCountLong * sf.blockSizeLong; val avail = sf.availableBlocksLong * sf.blockSizeLong
        val bi = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val level = bi?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1; val scale = bi?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
        val status = when (bi?.getIntExtra(BatteryManager.EXTRA_STATUS, -1)) { BatteryManager.BATTERY_STATUS_CHARGING -> "充电中"; BatteryManager.BATTERY_STATUS_FULL -> "已充满"; BatteryManager.BATTERY_STATUS_DISCHARGING -> "使用中"; else -> "未知" }
        val temp = (bi?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10.0
        val ext = File(getExternalFilesDir(null)?.absolutePath ?: filesDir.absolutePath)
        return "内部存储：总计 ${gb(total)} · 可用 ${gb(avail)} · 已用 ${String.format(Locale.US, "%.1f", (total - avail) * 100.0 / total)}%\n应用外部目录：${ext.absolutePath}\n电池电量：${if (level >= 0) "${level * 100 / scale}%" else "不可用"}\n电池状态：$status · 温度 ${String.format(Locale.US, "%.1f", temp)} ℃\n\n（Android 10+ 限制读取其他应用/系统级传感器，本端仅展示系统公开 API 数据）"
    }
    private fun catalog() = "参考图吧工具箱 CE 分类（135 款目录）：\n• 处理器：CPU 信息、跑分、稳定性\n• 内存：容量/时序/读写测试\n• 显卡：型号/驱动/压力测试\n• 显示器：坏点/色域测试\n• 硬盘：SMART/测速/健康度\n• 主板/BIOS、网络、外设、其他\n\nAndroid 本端内置：硬件信息、整数跑分、存储与电池、目录摘要。桌面完整工具请在 Ubuntu / Windows 端运行。"
}
