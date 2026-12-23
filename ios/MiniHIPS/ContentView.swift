import SwiftUI

struct Rule: Identifiable, Codable { var id = UUID(); var process: String; var path: String; var access: String; var action: String; var enabled: Bool }
enum Lang: String { case zh, tw, en }
struct L {
    let lang: Lang
    func t(_ k: String) -> String {
        let i: Int = lang == .zh ? 0 : lang == .tw ? 1 : 2
        let m: [String:[String]] = [
          "title":["MiniHIPS 原生版","MiniHIPS 原生版","MiniHIPS Native"],
          "sub":["iOS 规则管理与离线审计控制台（不含内核拦截）","iOS 規則管理與離線稽核控制台（不含核心攔截）","iOS rule manager & offline audit console (no kernel interception)"],
          "rules":["权限规则","權限規則","Rules"],"audit":["审计","稽核","Audit"],"about":["关于","關於","About"],
          "add":["添加规则","新增規則","Add rule"],"test":["测试路径","測試路徑","Test path"],"check":["检查","檢查","Check"],
          "process":["进程（如 bash 或 *）","程序（如 bash 或 *）","Process (e.g. bash or *)"],"path":["路径通配（如 **/.ssh/id_*）","路徑萬用字元（如 **/.ssh/id_*）","Path pattern"],
          "denied":["命中拒绝规则：已阻止","命中拒絕規則：已阻止","Denied by rule: blocked"],"allowed":["未命中拒绝规则：允许","未命中拒絕規則：允許","No deny rule matched: allowed"],
          "aboutText":["提供真实的规则增删、启停、通配测试与本地持久化。MiniHIPS 的 Linux ptrace 文件拦截不在 iOS 端实现。","提供真實的規則增刪、啟停、萬用字元測試與本地持久化。MiniHIPS 的 Linux ptrace 檔案攔截不在 iOS 端實作。","Real rule CRUD, toggles, wildcard tests and local persistence. Linux ptrace interception is not implemented on iOS."]
        ]
        return m[k]?[i] ?? k
    }
}
struct ContentView: View {
    @State var lang: Lang = .zh
    @State var tab = 0
    @State var rules: [Rule] = [Rule(process:"*",path:"**/.ssh/id_*",access:"read",action:"deny",enabled:true),Rule(process:"*",path:"/etc/shadow",access:"read",action:"deny",enabled:true),Rule(process:"*",path:"**/*.key",access:"any",action:"audit",enabled:true)]
    @State var process = "*", path = "", access = "any", action = "deny"
    @State var testPath = "", result = ""
    var l: L { L(lang: lang) }
    var body: some View {
        NavigationStack { VStack(spacing: 0) {
            HStack { Text(l.t("title")).font(.title2.bold()); Spacer()
                ForEach([Lang.zh, .tw, .en], id: \.self) { x in Button(x == .zh ? "中文" : x == .tw ? "繁" : "EN") { lang = x }.font(.caption.bold()).padding(.horizontal,8).padding(.vertical,5).background(lang == x ? Color.teal : Color(.secondarySystemBackground)).foregroundStyle(lang == x ? .white : .secondary).clipShape(Capsule()) }
            }.padding()
            Text(l.t("sub")).font(.caption).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal)
            Picker("", selection: $tab) { Text(l.t("rules")).tag(0); Text(l.t("audit")).tag(1); Text(l.t("about")).tag(2) }.pickerStyle(.segmented).padding()
            ScrollView { VStack(spacing: 10) {
                if tab == 0 { ruleEditor; ForEach($rules) { $r in HStack { Circle().fill(r.enabled ? Color.green : Color.gray).frame(width:10,height:10); VStack(alignment:.leading) { Text(r.path).font(.headline); Text("\(r.process) · \(r.access) · \(r.action)").font(.caption).foregroundStyle(.secondary) }; Spacer(); Toggle("", isOn:$r.enabled).labelsHidden(); Button("×"){ rules.removeAll{$0.id == r.id} } }.padding().background(Color(.secondarySystemBackground)).clipShape(RoundedRectangle(cornerRadius:14)) } }
                if tab == 1 { VStack(alignment:.leading,spacing:8) { Text(l.t("test")).font(.caption).foregroundStyle(.secondary); TextField("path", text:$testPath).textFieldStyle(.roundedBorder); Button(l.t("check")){ check() }.buttonStyle(.borderedProminent); Text(result).font(.headline) }.padding().background(Color(.secondarySystemBackground)).clipShape(RoundedRectangle(cornerRadius:14)) }
                if tab == 2 { Text(l.t("aboutText")).padding().background(Color(.secondarySystemBackground)).clipShape(RoundedRectangle(cornerRadius:14)) }
            }.padding() }.background(Color(.systemGroupedBackground)) }
        }.toolbar(.hidden, for: .navigationBar) }.onChange(of: rules) { _, v in save(v) }.onAppear { load() }
    }
    var ruleEditor: some View { VStack(spacing:8) { TextField(l.t("process"), text:$process).textFieldStyle(.roundedBorder); TextField(l.t("path"), text:$path).textFieldStyle(.roundedBorder); HStack { Picker("", selection:$access){ Text("any").tag("any");Text("read").tag("read");Text("write").tag("write") }; Picker("", selection:$action){ Text("deny").tag("deny");Text("allow").tag("allow");Text("audit").tag("audit") }; Button(l.t("add")){ if !path.isEmpty { rules.append(Rule(process:process.isEmpty ? "*":process,path:path,access:access,action:action,enabled:true)); path="" } } }.buttonStyle(.bordered) }.padding().background(Color(.secondarySystemBackground)).clipShape(RoundedRectangle(cornerRadius:14)) }
    func glob(_ p: String, _ t: String) -> Bool {
        let a=Array(p), b=Array(t); var memo=[String:Bool]()
        func go(_ i:Int,_ j:Int)->Bool { let k="\(i),\(j)"; if let v=memo[k]{return v}; var r=false
            if i==a.count { r = j==b.count } else if a[i]=="*" { if i+1<a.count && a[i+1]=="*" { r = go(i+2,j) || (j<b.count && b[j] != "/" && go(i,j+1)) || (j<b.count && b[j]=="/" && go(i+2,j+1)) } else { r = go(i+1,j) || (j<b.count && b[j] != "/" && go(i,j+1)) } } else if a[i]=="?" { r = j<b.count && b[j] != "/" && go(i+1,j+1) } else { r = j<b.count && a[i]==b[j] && go(i+1,j+1) }
            memo[k]=r; return r }
        return go(0,0)
    }
    func check(){ let hit=rules.first{ $0.enabled && glob($0.path,testPath) }; result = hit?.action == "deny" ? l.t("denied") : l.t("allowed") }
    func save(_ v:[Rule]){ if let d=try? JSONEncoder().encode(v){ UserDefaults.standard.set(d,forKey:"minihips_rules") } }
    func load(){ if let d=UserDefaults.standard.data(forKey:"minihips_rules"), let v=try? JSONDecoder().decode([Rule].self,from:d){ rules=v } }
}
