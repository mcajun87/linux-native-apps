package com.macang.minihips

import android.app.Activity
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.*
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : Activity() {
    data class Rule(var process: String, var path: String, var access: String, var action: String, var enabled: Boolean)
    var lang = "zh"; var tab = 0
    val rules = mutableListOf<Rule>(); val logs = mutableListOf<String>()
    lateinit var root: LinearLayout; lateinit var body: LinearLayout
    val bg = Color.parseColor("#F4F5F7"); val card = Color.WHITE; val ink = Color.parseColor("#16181D")
    val muted = Color.parseColor("#70757F"); val accent = Color.parseColor("#1F7A8C"); val accentSoft = Color.parseColor("#E5F2F4")
    val red = Color.parseColor("#C62828"); val green = Color.parseColor("#1B873F"); val warn = Color.parseColor("#B26A00")
    val regular by lazy { try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Regular.otf") } catch (_: Exception) { Typeface.DEFAULT } }
    val bold by lazy { try { Typeface.createFromAsset(assets, "fonts/SourceHanSansCN-Bold.otf") } catch (_: Exception) { Typeface.DEFAULT_BOLD } }

    fun s(k: String): String {
        val m = mapOf(
            "title" to arrayOf("MiniHIPS 原生版","MiniHIPS 原生版","MiniHIPS Native"),
            "sub" to arrayOf("Android 规则管理与离线审计控制台（不含内核拦截）","Android 規則管理與離線稽核控制台（不含核心攔截）","Android rule manager & offline audit console (no kernel interception)"),
            "rules" to arrayOf("权限规则","權限規則","Rules"), "audit" to arrayOf("审计","稽核","Audit"), "about" to arrayOf("关于","關於","About"),
            "add" to arrayOf("添加规则","新增規則","Add rule"), "test" to arrayOf("测试路径","測試路徑","Test path"), "run" to arrayOf("检查","檢查","Check"),
            "save" to arrayOf("已保存","已儲存","Saved"), "empty" to arrayOf("暂无规则","暫無規則","No rules"),
            "aboutText" to arrayOf("本端提供真实的规则增删、启停、通配匹配测试与本地持久化。MiniHIPS 的 Linux ptrace 文件拦截不在 Android 端实现。","本端提供真實的規則增刪、啟停、萬用字元比對測試與本地持久化。MiniHIPS 的 Linux ptrace 檔案攔截不在 Android 端實作。","Real rule CRUD, toggles, wildcard matching test and local persistence. Linux ptrace file interception is not implemented on Android."),
            "allow" to arrayOf("允许","允許","Allow"), "deny" to arrayOf("拒绝","拒絕","Deny"), "auditAct" to arrayOf("审计","稽核","Audit"),
            "read" to arrayOf("读取","讀取","read"), "write" to arrayOf("写入","寫入","write"), "any" to arrayOf("任意","任意","any"),
            "denied" to arrayOf("命中拒绝规则：已阻止","命中拒絕規則：已阻止","Denied by rule: blocked"),
            "allowed" to arrayOf("未命中拒绝规则：允许","未命中拒絕規則：允許","No deny rule matched: allowed"),
            "audited" to arrayOf("命中审计规则：已记录","命中稽核規則：已記錄","Matched audit rule: logged"),
            "process" to arrayOf("进程（如 bash 或 *）","程序（如 bash 或 *）","Process (e.g. bash or *)"), "path" to arrayOf("路径通配（如 **/.ssh/id_*）","路徑萬用字元（如 **/.ssh/id_*）","Path pattern (e.g. **/.ssh/id_*)")
        )
        val i = if (lang=="zh") 0 else if (lang=="tw") 1 else 2
        return m[k]?.get(i) ?: k
    }
    fun tr(v: String): String = when (v) { "read" -> s("read"); "write" -> s("write"); "any" -> s("any"); "allow" -> s("allow"); "deny" -> s("deny"); "audit" -> s("auditAct"); else -> v }
    fun dp(v: Int) = (v * resources.displayMetrics.density + .5f).toInt()
    fun round(c: Int, r: Int, stroke: Int = 0): GradientDrawable = GradientDrawable().apply { setColor(c); cornerRadius = dp(r) * 1f; if (stroke != 0) setStroke(dp(1), stroke) }
    fun tv(txt: String, size: Float, color: Int, isBold: Boolean = false) = TextView(this).apply { text = txt; textSize = size; setTextColor(color); typeface = if (isBold) bold else regular; includeFontPadding = false }
    fun btn(txt: String, fg: Int, b: Int, stroke: Int = 0) = tv(txt, 13.5f, fg, true).apply { gravity = Gravity.CENTER; setPadding(dp(14), dp(9), dp(14), dp(9)); background = round(b, 18, stroke); isClickable = true }
    fun load() {
        rules.clear(); val raw = getSharedPreferences("minihips", MODE_PRIVATE).getString("rules", null)
        if (raw == null) { rules.addAll(listOf(Rule("*","**/.ssh/id_*","read","deny",true), Rule("*","/etc/shadow","read","deny",true), Rule("*","**/*.key","any","audit",true), Rule("*","**/secret*","any","deny",true))) }
        else try { val a = JSONArray(raw); for (i in 0 until a.length()) { val o = a.getJSONObject(i); rules.add(Rule(o.optString("process","*"), o.optString("path"), o.optString("access","any"), o.optString("action","allow"), o.optBoolean("enabled",true))) } } catch (_: Exception) {}
    }
    fun save() { val a = JSONArray(); for (r in rules) a.put(JSONObject().put("process",r.process).put("path",r.path).put("access",r.access).put("action",r.action).put("enabled",r.enabled)); getSharedPreferences("minihips", MODE_PRIVATE).edit().putString("rules",a.toString()).apply(); Toast.makeText(this,s("save"),Toast.LENGTH_SHORT).show() }
    override fun onCreate(b: Bundle?) { super.onCreate(b); window.statusBarColor = bg; window.navigationBarColor = Color.WHITE; load(); root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(bg); fitsSystemWindows = true }; setContentView(root); render() }
    fun render() {
        root.removeAllViews(); root.addView(header()); root.addView(tabs())
        val sv = ScrollView(this); body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(10), dp(16), dp(28)) }; sv.addView(body); root.addView(sv, LinearLayout.LayoutParams(-1, 0, 1f))
        when (tab) { 0 -> renderRules(); 1 -> renderAudit(); else -> renderAbout() }
    }
    fun header(): View {
        val v = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(16), dp(18), dp(8)); setBackgroundColor(Color.WHITE) }
        val h = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val t = tv(s("title"), 22f, ink, true); h.addView(t, LinearLayout.LayoutParams(0, -2, 1f))
        for ((code, label) in listOf("zh" to "中文","tw" to "繁","en" to "EN")) { val b = btn(label, if (lang==code) Color.WHITE else muted, if (lang==code) accent else Color.parseColor("#EEF0F3")); b.setPadding(dp(10),dp(5),dp(10),dp(5)); b.setOnClickListener { lang=code; render() }; h.addView(b, LinearLayout.LayoutParams(-2,-2).apply { marginStart=dp(5) }) }
        v.addView(h); v.addView(tv(s("sub"), 12.5f, muted).also { it.setPadding(0,dp(6),0,dp(4)) }); return v
    }
    fun tabs(): View {
        val h = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(14), dp(6), dp(14), dp(8)); setBackgroundColor(Color.WHITE) }
        for ((i,k) in listOf("rules","audit","about").withIndex()) { val b = btn(s(k), if (tab==i) accent else muted, if (tab==i) accentSoft else Color.TRANSPARENT); b.layoutParams = LinearLayout.LayoutParams(0,-2,1f).apply { marginStart=dp(3); marginEnd=dp(3) }; b.setOnClickListener { tab=i; render() }; h.addView(b) }
        return h
    }
    fun renderRules() {
        val addCard = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14),dp(12),dp(14),dp(12)); background = round(card, 20); elevation = dp(1).toFloat() }
        val p = EditText(this).apply { hint=s("process"); setText("*"); textSize=14f; setTextColor(ink); setHintTextColor(muted) }
        val path = EditText(this).apply { hint=s("path"); textSize=14f; setTextColor(ink); setHintTextColor(muted); setSingleLine(true) }
        addCard.addView(p); addCard.addView(path)
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val acc = TextView(this).apply { text=s("any"); setPadding(dp(10),dp(7),dp(10),dp(7)); setTextColor(ink); background=round(Color.parseColor("#EEF0F3"),14); textSize=13f; setOnClickListener { val list=listOf("any","read","write"); val cur=list.indexOf(this.tag ?: "any"); tag=list[(cur+1)%3]; text=s((tag as String)) } }
        val act = TextView(this).apply { text=s("deny"); tag="deny"; setPadding(dp(10),dp(7),dp(10),dp(7)); setTextColor(ink); background=round(Color.parseColor("#EEF0F3"),14); textSize=13f; setOnClickListener { val list=listOf("deny","allow","audit"); val cur=list.indexOf(this.tag ?: "deny"); tag=list[(cur+1)%3]; text=s(tag as String) } }
        row.addView(acc); row.addView(Space(this), LinearLayout.LayoutParams(dp(8),1)); row.addView(act); row.addView(Space(this), LinearLayout.LayoutParams(0,1,1f))
        val add = btn(s("add"), Color.WHITE, accent); add.setOnClickListener { val pa=path.text.toString().trim(); if (pa.isBlank()) return@setOnClickListener; rules.add(Rule(p.text.toString().trim().ifBlank{"*"},pa,acc.tag as String,act.tag as String,true)); save(); render() }; row.addView(add)
        addCard.addView(row, LinearLayout.LayoutParams(-1,-2).apply { topMargin=dp(6) }); body.addView(addCard, LinearLayout.LayoutParams(-1,-2).apply { bottomMargin=dp(12) })
        if (rules.isEmpty()) body.addView(tv(s("empty"),14f,muted).also { it.setPadding(0,dp(20),0,dp(20)) })
        for ((idx,r) in rules.withIndex()) {
            val c = LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(14),dp(11),dp(14),dp(11)); background=round(card,18,Color.parseColor("#E6E8EC")); setOnClickListener { r.enabled=!r.enabled; save(); render() } }
            val h=LinearLayout(this).apply { orientation=LinearLayout.HORIZONTAL; gravity=Gravity.CENTER_VERTICAL }
            val dot=TextView(this).apply { text="●"; textSize=12f; setTextColor(if(r.enabled) green else muted); background=round(if(r.enabled) Color.parseColor("#DAFBE1") else Color.parseColor("#EEF0F3"),9); setPadding(dp(6),dp(3),dp(6),dp(3)) }
            h.addView(dot); h.addView(Space(this), LinearLayout.LayoutParams(dp(8),1))
            val pname=tv(r.process,13f,muted,true); h.addView(pname,LinearLayout.LayoutParams(0,-2,1f))
            val ac=if(r.enabled) when(r.action){"deny"->red;"audit"->warn;else->green} else muted
            h.addView(tv(s(r.action),12.5f,ac,true))
            val del=btn("×", muted, Color.parseColor("#EEF0F3")); del.setPadding(dp(8),dp(3),dp(8),dp(3)); del.setOnClickListener { rules.removeAt(idx); save(); render() }; h.addView(del, LinearLayout.LayoutParams(-2,-2).apply { marginStart=dp(6) })
            c.addView(h); c.addView(tv(r.path,15f,ink,true).also { it.setPadding(0,dp(7),0,dp(4)) }); c.addView(tv("${s("access")} · ${tr(r.access)}    ${s("action")} · ${tr(r.action)}",12f,muted)); body.addView(c, LinearLayout.LayoutParams(-1,-2).apply { bottomMargin=dp(9) })
        }
    }
    fun renderAudit() {
        val c=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(14),dp(12),dp(14),dp(12)); background=round(card,20) }
        val input=EditText(this).apply { hint="例如 /etc/shadow 或 /home/user/.ssh/id_rsa"; textSize=14f; setTextColor(ink); setHintTextColor(muted); setSingleLine(true) }
        c.addView(tv(s("test"),13f,muted,true)); c.addView(input)
        val run=btn(s("run"),Color.WHITE,accent).apply { layoutParams=LinearLayout.LayoutParams(-1,-2).apply { topMargin=dp(8) } }
        c.addView(run); val result=tv("",14f,ink,true); result.setPadding(0,dp(10),0,0); c.addView(result)
        val logBox=tv("",12.5f,muted); logBox.setPadding(0,dp(14),0,0); logBox.setLineSpacing(dp(3).toFloat(),1.15f)
        fun refreshLog(){ logBox.text=if(logs.isEmpty()) "—" else logs.joinToString("\n") }
        refreshLog()
        run.setOnClickListener { val path=input.text.toString().trim(); if(path.isBlank()) return@setOnClickListener
            var hit: Rule?=null
            for(r in rules){ if(!r.enabled) continue; if(glob(r.path,path)){ hit=r; break } }
            val msg=when(hit?.action){"deny"->s("denied");"audit"->s("audited");else->s("allowed")}
            result.text=msg; result.setTextColor(when(hit?.action){"deny"->red;"audit"->warn;else->green})
            logs.add(0,"${System.currentTimeMillis()%100000}  $msg  $path"); if(logs.size>20) logs.removeAt(logs.size-1); refreshLog()
        }
        c.addView(logBox); body.addView(c,LinearLayout.LayoutParams(-1,-2))
    }
    fun renderAbout() { val c=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(16),dp(16),dp(16),dp(16)); background=round(card,20) }; c.addView(tv(s("title"),18f,ink,true)); c.addView(tv(s("aboutText"),14f,muted).also { it.setPadding(0,dp(10),0,0); it.setLineSpacing(dp(3).toFloat(),1.22f) }); body.addView(c,LinearLayout.LayoutParams(-1,-2)) }
    fun glob(p: String, t: String): Boolean {
        val a=p.toCharArray(); val b=t.toCharArray(); val memo=Array(a.size+1){IntArray(b.size+1){-1}}
        fun go(i:Int,j:Int):Boolean { if(memo[i][j]!=-1) return memo[i][j]==1
            val r=if(i==a.size) j==b.size else if(a[i]=='*'){ if(i+1<a.size && a[i+1]=='*'){ var k=j; var ok=false; while(k<=b.size){ if(go(i+2,k)){ok=true;break}; if(k<b.size && b[k]=='/') break; k++ }; go(i+2,j)|| (j<b.size && b[j]!='/' && go(i,j+1)) || ok }
                else { (j<b.size && b[j]!='/' && go(i,j+1)) || go(i+1,j) }
            } else if(a[i]=='?') j<b.size && b[j]!='/' && go(i+1,j+1) else j<b.size && a[i]==b[j] && go(i+1,j+1)
            memo[i][j]=if(r)1 else 0; return r }; return go(0,0)
    }
}
