import SwiftUI

struct AutoItem: Codable, Identifiable { var id = UUID(); var name: String; var desc: String; var schedule: String; var repo: String; var active: Bool }
struct ConvItem: Codable, Identifiable { var id = UUID(); var title: String; var agent: String; var ts: String }

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @AppStorage("model") private var model = "gpt-4o-mini"
    @AppStorage("api") private var api = "https://api.openai.com/v1"
    @State private var tab = 2
    @State private var autos: [AutoItem] = ContentView.loadAutos()
    @State private var convs: [ConvItem] = []
    @State private var query = ""
    @State private var newName = ""
    @State private var newDesc = ""
    private let blue = Color(red: 0.231, green: 0.51, blue: 0.965)
    private var bg: Color { dark ? Color(red: 0.05, green: 0.065, blue: 0.09) : Color(red: 0.96, green: 0.96, blue: 0.97) }
    private var cardBg: Color { dark ? Color(red: 0.086, green: 0.106, blue: 0.133) : .white }
    private var text: Color { dark ? Color(red: 0.902, green: 0.929, blue: 0.953) : Color(red: 0.1, green: 0.13, blue: 0.2) }
    private var muted: Color { dark ? Color(red: 0.545, green: 0.58, blue: 0.62) : Color(red: 0.4, green: 0.45, blue: 0.52) }

    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { Text("OH").font(.system(size: 15, weight: .bold)).foregroundColor(.white).padding(8).background(blue).clipShape(RoundedRectangle(cornerRadius: 10)); Text("OpenHands · Agent Canvas").font(.system(size: 21, weight: .bold)).foregroundColor(text); Spacer() }
                    Text("v1.0.0 · iOS 原生版 · Local").font(.system(size: 12)).foregroundColor(muted)
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(["New Chat","Customize","Automate","Conversations"], id: \.self) { t in let i = ["New Chat","Customize","Automate","Conversations"].firstIndex(of: t) ?? 0; Button(t) { tab = i }.font(.system(size: 13, weight: .semibold)).foregroundColor(tab == i ? .white : muted).padding(.horizontal, 14).padding(.vertical, 8).background(tab == i ? blue : cardBg).clipShape(Capsule()) } } }
                    if tab == 2 {
                        card("Automations", "Put your agents to work on a schedule or in response to events.")
                        VStack(alignment: .leading, spacing: 8) { Text("Add Automation").font(.system(size: 15, weight: .bold)).foregroundColor(text); TextField("Name", text: $newName).textFieldStyle(.roundedBorder); TextField("Description", text: $newDesc).textFieldStyle(.roundedBorder); Button("Add") { if !newName.trimmingCharacters(in: .whitespaces).isEmpty { autos.append(AutoItem(name: newName, desc: newDesc.isEmpty ? "Custom automation" : newDesc, schedule: "Every day at 9:00 AM", repo: "repo:local/workspace", active: true)); save(); newName = ""; newDesc = "" } }.foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 9).background(blue).clipShape(RoundedRectangle(cornerRadius: 12)) }.padding(16).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        ForEach($autos) { $a in
                            VStack(alignment: .leading, spacing: 8) { HStack { Text((a.active ? "● " : "○ ") + a.name).font(.system(size: 16, weight: .bold)).foregroundColor(text); Spacer(); Toggle("", isOn: $a.active).labelsHidden().onChange(of: a.active) { _ in save() } }; Text(a.desc).font(.system(size: 12)).foregroundColor(muted); Text("\(a.schedule) · \(a.repo)").font(.system(size: 11)).foregroundColor(muted); HStack { Button("▶ Run") { convs.append(ConvItem(title: a.name, agent: "OpenHands", ts: "run: " + a.desc)); tab = 3 }.foregroundColor(.white).padding(.horizontal, 14).padding(.vertical, 7).background(blue).clipShape(RoundedRectangle(cornerRadius: 10)); Button("Delete") { autos.removeAll { $0.id == a.id }; save() }.foregroundColor(.red) } }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        }
                    } else if tab == 0 || tab == 3 {
                        card(tab == 0 ? "New Chat" : "Conversations", "What should we work on? 会话数 \(convs.count)")
                        VStack(alignment: .leading, spacing: 8) { TextField("Ask OpenHands... (offline demo mode)", text: $query).textFieldStyle(.roundedBorder); Button("Send") { if !query.trimmingCharacters(in: .whitespaces).isEmpty { convs.append(ConvItem(title: String(query.prefix(24)), agent: "OpenHands", ts: "Local demo reply: 已记录请求（iOS 精简端不含网络请求）")); query = "" } }.foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 9).background(blue).clipShape(RoundedRectangle(cornerRadius: 12)) }.padding(16).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        ForEach(convs.reversed()) { c in card(c.title, "\(c.agent) · \(c.ts)") }
                    } else {
                        card("Customize", "Agents：OpenHands / Claude Code / Codex / Gemini / Pi / OpenCode\niOS 端仅展示可用 Agent 列表。")
                        VStack(alignment: .leading, spacing: 8) { Text("Model & API").font(.system(size: 15, weight: .bold)).foregroundColor(text); TextField("API Base URL", text: $api).textFieldStyle(.roundedBorder); TextField("Model", text: $model).textFieldStyle(.roundedBorder); Text("配置仅保存到本机 UserDefaults。").font(.system(size: 12)).foregroundColor(muted) }.padding(16).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        card("关于", "OpenHands Agent Canvas 原生版 1.0.0 · iOS SwiftUI 源码（iOS 16+，bundle id com.openhands.canvas）。\n\n精简说明：本地自动化/会话/配置管理，不含 Agent Server 沙箱与真实模型网络请求。Linux 无 Xcode 未编译、未真机测试。")
                    }
                }.padding(16)
            }
        }
    }
    private func card(_ t: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 6) { Text(t).font(.system(size: 16, weight: .bold)).foregroundColor(text); Text(b).font(.system(size: 13)).foregroundColor(muted).fixedSize(horizontal: false, vertical: true) }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20)) }
    private func save() { if let d = try? JSONEncoder().encode(autos) { UserDefaults.standard.set(d, forKey: "oh_autos") } }
    static func loadAutos() -> [AutoItem] {
        if let d = UserDefaults.standard.data(forKey: "oh_autos"), let a = try? JSONDecoder().decode([AutoItem].self, from: d), !a.isEmpty { return a }
        return [AutoItem(name: "PR Triage Digest", desc: "Summarize new pull requests, label them by risk, and post a daily digest to Slack.", schedule: "Every weekday at 9:00 AM", repo: "repo:acme/backend", active: true), AutoItem(name: "Nightly Security Pass", desc: "Scan dependencies and recent changes for security issues every night.", schedule: "Every day at 2:00 AM", repo: "repo:acme/backend", active: true), AutoItem(name: "Dependency Upgrade Bot", desc: "Keep dependencies current with grouped upgrade pull requests.", schedule: "Every Monday at 8:00 AM", repo: "repo:acme/frontend", active: false), AutoItem(name: "Release Notes Writer", desc: "Draft release notes from merged pull requests before each release.", schedule: "On release branch push", repo: "repo:acme/backend", active: false)]
    }
}
