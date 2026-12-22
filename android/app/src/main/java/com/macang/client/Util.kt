package com.macang.client

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

object U {
    private val iso = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US).apply { timeZone = TimeZone.getTimeZone("UTC") }

    fun parseIso(s: String): Date? = try { iso.parse(s) } catch (_: Exception) { null }

    fun fmtAgo(s: String): String {
        val d = parseIso(s) ?: return ""
        val diff = (System.currentTimeMillis() - d.time) / 1000
        return when {
            diff < 60 -> "刚刚"
            diff < 3600 -> "${diff / 60} 分钟前"
            diff < 86400 -> "${diff / 3600} 小时前"
            diff < 86400 * 30 -> "${diff / 86400} 天前"
            else -> {
                val f = SimpleDateFormat("yyyy年M月d日", Locale.CHINA)
                f.format(d)
            }
        }
    }

    fun fmtDate(s: String): String {
        val d = parseIso(s) ?: return s.take(10)
        return SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.CHINA).format(d)
    }

    fun knum(n: Long): String = when {
        n >= 10000 -> String.format(Locale.US, "%.1f万", n / 10000.0)
        n >= 1000 -> String.format(Locale.US, "%.1fk", n / 1000.0)
        else -> n.toString()
    }

    fun fmtNum(n: Long): String = when {
        n >= 100000000 -> String.format(Locale.US, "%.2f亿", n / 100000000.0)
        n >= 10000 -> String.format(Locale.US, "%.1f万", n / 10000.0)
        else -> n.toString()
    }

    fun fmtBytes(b: Long): String = when {
        b >= 1024L * 1024 * 1024 -> String.format(Locale.US, "%.2f GB", b / 1073741824.0)
        b >= 1024L * 1024 -> String.format(Locale.US, "%.2f MB", b / 1048576.0)
        b >= 1024 -> String.format(Locale.US, "%.1f KB", b / 1024.0)
        else -> "$b B"
    }

    private val LANG = mapOf(
        "JavaScript" to "脚本语言", "TypeScript" to "强类型脚本", "Python" to "Python 语言", "HTML" to "网页结构",
        "CSS" to "网页样式", "Java" to "Java 语言", "Go" to "Go 语言", "Rust" to "Rust 语言", "C" to "C 语言",
        "C++" to "C++ 语言", "C#" to "C# 语言", "Shell" to "命令行脚本", "Dockerfile" to "容器构建",
        "Makefile" to "构建脚本", "Markdown" to "文档", "Ruby" to "Ruby 语言", "PHP" to "PHP 语言",
        "Swift" to "Swift 语言", "Kotlin" to "Kotlin 语言", "Vue" to "Vue 界面", "SCSS" to "样式预处理",
    )

    fun langZh(l: String?): String {
        if (l.isNullOrBlank()) return ""
        return LANG[l] ?: "$l 语言"
    }

    fun avatarColor(seed: String): Int {
        val colors = intArrayOf(0xFF0969DA.toInt(), 0xFF8250DF.toInt(), 0xFF1A7F37.toInt(), 0xFF9A6700.toInt(), 0xFFCF222E.toInt(), 0xFF0A7B83.toInt(), 0xFFBF3989.toInt(), 0xFF57606A.toInt())
        val h = seed.fold(7) { a, c -> a * 31 + c.code }
        return colors[Math.floorMod(h, colors.size)]
    }

    /** 把 README / Release 说明 / Issue 正文的 Markdown 转成适合手机 TextView 的可读纯文本。 */
    fun mdToPlain(src: String): String {
        val s = src.replace("\r\n", "\n")
        val out = StringBuilder()
        var inCode = false
        for (raw in s.split("\n")) {
            val line = raw.trimEnd()
            if (line.trim().startsWith("```")) { inCode = !inCode; continue }
            if (inCode) { out.append("    ").append(line).append('\n'); continue }
            var l = line
            // HTML 标签处理
            val low = l.trim().lowercase()
            if (low.startsWith("<") && (low.contains("<p") || low.contains("<div") || low.contains("<img") || low.contains("<a ") || low.contains("<br") || low.contains("<b>") || low.contains("</p") || low.contains("<h1") || low.contains("<h2") || low.contains("<h3") || low.contains("<table") || low.contains("<center") || low.contains("<span") || low.contains("<details") || low.contains("<summary") || low.contains("<ul") || low.contains("<li"))) {
                val t = l.replace(Regex("<br\\s*/?>", RegexOption.IGNORE_CASE), "\n")
                    .replace(Regex("</(p|div|h\\d|li|tr)>", RegexOption.IGNORE_CASE), "\n")
                    .replace(Regex("<[^>]+>"), "")
                    .replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'")
                l = t
            }
            l = l.replace(Regex("!\\[([^\\]]*)\\]\\([^)]*\\)")) { m -> if (m.groupValues[1].isNotBlank()) "［图片：${m.groupValues[1]}］" else "［图片］" }
            l = l.replace(Regex("\\[([^\\]]+)\\]\\([^)]*\\)"), "$1")
            l = l.replace(Regex("^#{1,6}\\s*"), "")
            l = l.replace("**", "").replace("__", "").replace("`", "")
            if (Regex("^\\s*([-*_]\\s*){3,}$").matches(l)) { out.append("──────────\n"); continue }
            l = l.replace(Regex("^(\\s*)[*+-]\\s+"), "$1• ")
            if (Regex("^\\s*\\|?\\s*:?-{2,}:?\\s*\\|.*").matches(l)) continue // 表格分隔行
            l = l.replace(Regex("^\\s*\\|"), "").replace(Regex("\\|\\s*$"), "").replace("|", " · ")
            out.append(l).append('\n')
        }
        return out.toString().replace(Regex("\n{3,}"), "\n\n").trim()
    }

    fun ext(path: String): String = path.substringAfterLast('.', "").lowercase()
    fun isImage(path: String): Boolean = ext(path) in setOf("png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg")
}
