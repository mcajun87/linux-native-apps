import SwiftUI
import Security

let dshModels: [(String, String)] = [
    ("DeepSeek V4.1 通用对话", "deepseek-chat"),
    ("DeepSeek V4.1 深度思考", "deepseek-reasoner"),
    ("DeepSeek V4.1 Flash", "deepseek-v4-1-flash-261017"),
]
let fusionNodes: [(String, String, String)] = [
    ("codex-orchestrator", "Codex 桌面主控 · gpt-6.2-sol high", "codex"),
    ("antigravity", "Antigravity · agy / gemini-4-neon-high", "agy"),
    ("deepseek-v4-1-flash", "DeepSeek V4.1 Flash · 豆包 CLI", "doubao"),
    ("codex-worker", "Codex 执行节点", "codex"),
]
let policies = ["极致节省", "额度优先", "智能均衡", "性能优先", "原生优先"]

struct DshMsg: Codable, Identifiable { var id = UUID(); var role: String; var content: String }
struct Note: Codable, Identifiable { var id = UUID(); var k: String; var v: String }

func dshKeyGet() -> String {
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.deepseek.harness", kSecAttrAccount as String: "api_key", kSecReturnData as String: true, kSecMatchLimit as String: kSecMatchLimitOne]
    var item: CFTypeRef?
    if SecItemCopyMatching(q as CFDictionary, &item) == errSecSuccess, let d = item as? Data { return String(data: d, encoding: .utf8) ?? "" }
    return ""
}
func dshKeySet(_ v: String) {
    SecItemDelete([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.deepseek.harness", kSecAttrAccount as String: "api_key"] as CFDictionary)
    if !v.isEmpty { _ = SecItemAdd([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.deepseek.harness", kSecAttrAccount as String: "api_key", kSecValueData: v.data(using: .utf8) ?? Data()] as CFDictionary, nil) }
}

final class DshStore: ObservableObject {
    @AppStorage("dark") var dark = true
    @AppStorage("base") var base = "https://api.deepseek.com/v1"
    @AppStorage("model") var model = 0
    @AppStorage("custom") var custom = ""
    @AppStorage("policy") var policy = 2
    @AppStorage("messages") var messagesRaw = "[]"
    @AppStorage("notes") var notesRaw = "[]"
    @AppStorage("memories") var memoriesRaw = "[]"
    @AppStorage("theme") var theme = "system"
    @Published var key = dshKeyGet()
    func saveKey(_ k: String) { key = k; dshKeySet(k) }
    var messages: [DshMsg] { (try? JSONDecoder().decode([DshMsg].self, from: Data(messagesRaw.utf8))) ?? [] }
    func setMessages(_ m: [DshMsg]) { if let d = try? JSONEncoder().encode(m), let s = String(data: d, encoding: .utf8) { messagesRaw = s } }
    var memories: [String] { (try? JSONDecoder().decode([String].self, from: Data(memoriesRaw.utf8))) ?? [] }
    func setMemories(_ m: [String]) { if let d = try? JSONEncoder().encode(m), let s = String(data: d, encoding: .utf8) { memoriesRaw = s } }
    var notes: [Note] { (try? JSONDecoder().decode([Note].self, from: Data(notesRaw.utf8))) ?? [] }
    func setNotes(_ n: [Note]) { if let d = try? JSONEncoder().encode(n), let s = String(data: d, encoding: .utf8) { notesRaw = s } }
}

extension Color { init(dshHex: UInt) { self.init(red: Double((dshHex >> 16) & 0xff) / 255, green: Double((dshHex >> 8) & 0xff) / 255, blue: Double(dshHex & 0xff) / 255) } }

struct DshCard<Content: View>: View {
    let dark: Bool
    @ViewBuilder var content: () -> Content
    var body: some View {
        VStack(alignment: .leading, spacing: 10, content: content).padding(16).frame(maxWidth: .infinity, alignment: .leading)
            .background(dark ? Color(dshHex: 0x1B1E26) : Color.white).clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(dark ? Color(dshHex: 0x2C313E) : Color(dshHex: 0xE4E7EF), lineWidth: 1))
    }
}

struct ContentView: View {
    @StateObject private var store = DshStore()
    @State private var tab = 0
    @State private var input = ""
    @State private var sending = false
    @State private var status = ""
    @State private var keyDraft = ""
    @State private var baseDraft = ""
    @State private var customDraft = ""
    @State private var noteK = ""
    @State private var noteV = ""
    @State private var memInput = ""
    private var dark: Bool { store.theme == "system" ? false : store.theme == "dark" }
    private var bg: Color { dark ? Color(dshHex: 0x101217) : Color(dshHex: 0xF6F7FB) }
    private var text: Color { dark ? Color(dshHex: 0xF1F3F8) : Color(dshHex: 0x181A20) }
    private var muted: Color { dark ? Color(dshHex: 0x9AA1B0) : Color(dshHex: 0x6C7280) }
    private var accent: Color { Color(dshHex: dark ? 0xA8B8FF : 0x4D6BFE) }
    private var soft: Color { Color(dshHex: dark ? 0x252D4D : 0xE4E9FF) }
    private var fieldBg: Color { dark ? Color(dshHex: 0x232733) : Color(dshHex: 0xF3F5FA) }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("DS").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(.white).frame(width: 36, height: 36).background(accent).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                Text("DeepSeek Harness").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text)
                Spacer()
                Button(store.theme == "dark" ? "浅色" : "深色") { store.theme = store.theme == "dark" ? "light" : "dark" }
                    .font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(accent).padding(.horizontal, 14).padding(.vertical, 8).background(soft).clipShape(Capsule())
            }.padding(.horizontal, 18).padding(.top, 8).padding(.bottom, 8)
            ScrollView { VStack(alignment: .leading, spacing: 12) { if tab == 0 { chatView } else if tab == 1 { fusionView } else { meView } }.padding(16) }
            HStack(spacing: 6) {
                ForEach(Array([("bubble.left.and.bubble.right", "对话"), ("square.stack.3d.up", "协作"), ("person", "我的")].enumerated()), id: \.offset) { i, item in
                    Button { tab = i } label: {
                        VStack(spacing: 4) { Image(systemName: item.0).font(.system(size: 16, weight: .semibold)); Text(item.1).font(.custom("SourceHanSansCN-Regular", size: 11)) }
                            .foregroundStyle(tab == i ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(tab == i ? soft : Color.clear).clipShape(Capsule())
                    }
                }
            }.padding(.horizontal, 12).padding(.vertical, 8).background(dark ? Color(dshHex: 0x1B1E26) : .white).clipShape(Capsule())
                .overlay(Capsule().stroke(dark ? Color(dshHex: 0x2C313E) : Color(dshHex: 0xE4E7EF), lineWidth: 1)).padding(.horizontal, 14).padding(.bottom, 10)
        }.background(bg.ignoresSafeArea()).onAppear { keyDraft = store.key; baseDraft = store.base; customDraft = store.custom }
    }

    @ViewBuilder private var chatView: some View {
        DshCard(dark: dark) {
            Text("Harness 对话").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text)
            Text("模型：\(store.custom.trimmingCharacters(in: .whitespaces).isEmpty ? dshModels[min(store.model, dshModels.count - 1)].1 : store.custom) · DeepSeek 官方 API").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
        }
        DshCard(dark: dark) {
            TextEditor(text: $input).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text).frame(minHeight: 90).scrollContentBackground(.hidden).overlay(alignment: .topLeading) { if input.isEmpty { Text("输入任务…").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(muted).padding(.top, 8).allowsHitTesting(false) } }
            HStack(spacing: 8) {
                Button { Task { await send() } } label: { Text(sending ? "发送中…" : "发送").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }.disabled(sending)
                Button { store.setMessages([]) } label: { Text("清空").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(dark ? Color(dshHex: 0x1B1E26) : .white).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 16).stroke(dark ? Color(dshHex: 0x2C313E) : Color(dshHex: 0xE4E7EF))) }
            }
            if !status.isEmpty { Text(status).font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(.red) }
        }
        if store.messages.isEmpty { DshCard(dark: dark) { Text("DeepSeek Harness 原生版").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text); Text("原生 iPhone 客户端，直连 DeepSeek 官方 / OpenAI 兼容 API，共享上下文自动注入。记录仅保存在本机，API Key 存入系统钥匙串。").font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(muted) } }
        ForEach(store.messages) { m in DshCard(dark: dark) { Text(m.role == "user" ? "你" : "DeepSeek Harness").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(accent); Text(m.content).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text).textSelection(.enabled) } }
    }

    @ViewBuilder private var fusionView: some View {
        DshCard(dark: dark) {
            Text("Fusion 多模型协作").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text)
            Text("四个协作节点（Mars 0.8.3 语义）。本机 CLI 节点需在 Windows/Ubuntu 桌面端执行，iOS 端提供共享上下文与策略同步查看/编辑。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            ForEach(fusionNodes, id: \.0) { n in
                VStack(alignment: .leading, spacing: 3) { Text("● \(n.0)").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(accent); Text(n.1).font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted); Text("CLI：\(n.2) · 移动端不可执行").font(.custom("SourceHanSansCN-Regular", size: 11.5)).foregroundStyle(muted) }
                    .frame(maxWidth: .infinity, alignment: .leading).padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
            Text("智能调度策略").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text)
            ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 6) { ForEach(Array(policies.enumerated()), id: \.offset) { i, p in Button { store.policy = i } label: { Text(p).font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(store.policy == i ? accent : muted).padding(.horizontal, 12).padding(.vertical, 8).background(store.policy == i ? soft : fieldBg).clipShape(Capsule()) } } } }
            Text("当前策略：\(policies[min(store.policy, policies.count - 1)]) · 桌面端派发时使用").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
        }
        DshCard(dark: dark) {
            Text("共享上下文").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            Text("每次派发自动注入所有节点的提示词（关键结论 / 约束）。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            TextField("标题，如：接口规范", text: $noteK).font(.custom("SourceHanSansCN-Regular", size: 13.5)).padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
            TextField("内容", text: $noteV).font(.custom("SourceHanSansCN-Regular", size: 13.5)).padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
            Button { let k = noteK.trimmingCharacters(in: .whitespacesAndNewlines); let v = noteV.trimmingCharacters(in: .whitespacesAndNewlines); if !k.isEmpty && !v.isEmpty { var n = store.notes; n.append(Note(k: k, v: v)); store.setNotes(n); noteK = ""; noteV = "" } } label: { Text("添加上下文").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
            ForEach(store.notes) { n in
                HStack(alignment: .top) { VStack(alignment: .leading, spacing: 3) { Text(n.k).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(text); Text(n.v).font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted) }; Spacer(); Button("删除") { store.setNotes(store.notes.filter { $0.id != n.id }) }.font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(accent) }.padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
        }
    }

    @ViewBuilder private var meView: some View {
        DshCard(dark: dark) {
            Text("官方 API").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            Text("Base URL").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            TextField("https://api.deepseek.com/v1", text: $baseDraft).font(.custom("SourceHanSansCN-Regular", size: 13.5)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
            Text("API Key").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            SecureField("sk-…", text: $keyDraft).font(.custom("SourceHanSansCN-Regular", size: 13.5)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
            Text("自定义模型 ID（留空使用所选模型）").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            TextField("deepseek-chat", text: $customDraft).font(.custom("SourceHanSansCN-Regular", size: 13.5)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
            Button { store.base = baseDraft; store.custom = customDraft; store.saveKey(keyDraft); status = "已保存（API Key 存入系统钥匙串）" } label: { Text("保存配置").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
        }
        DshCard(dark: dark) {
            Text("模型选择").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            ForEach(Array(dshModels.enumerated()), id: \.offset) { i, m in
                Button { store.model = i } label: { VStack(alignment: .leading, spacing: 3) { Text((store.model == i ? "✓ " : "") + m.0).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(store.model == i ? accent : text); Text(m.1).font(.custom("SourceHanSansCN-Regular", size: 11.5)).foregroundStyle(muted) }.frame(maxWidth: .infinity, alignment: .leading).padding(12).background(store.model == i ? soft : fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
            }
        }
        DshCard(dark: dark) {
            Text("长期记忆（不限条数）").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            Text("跨会话保存在本机；每次对话自动注入全部记忆作为系统上下文，独立于 Fusion 共享上下文。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            HStack(spacing: 8) {
                TextField("例如：我的项目叫 d1x，使用 crDroid 17", text: $memInput).font(.custom("SourceHanSansCN-Regular", size: 13.5)).padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
                Button("添加") { let v = memInput.trimmingCharacters(in: .whitespacesAndNewlines); if !v.isEmpty { store.setMemories(store.memories + [v]); memInput = "" } }.font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(.white).padding(.horizontal, 14).padding(.vertical, 11).background(accent).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            if store.memories.isEmpty { Text("暂无长期记忆").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted) }
            ForEach(Array(store.memories.enumerated()), id: \.offset) { i, m in
                HStack { Text("• " + m).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(text); Spacer(); Button("删除") { var a = store.memories; a.remove(at: i); store.setMemories(a) }.font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(.red) }.padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
        }
        DshCard(dark: dark) {
            Text("外观").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            HStack(spacing: 6) { ForEach([("light", "浅色"), ("dark", "深色"), ("system", "跟随系统")], id: \.0) { k, label in Button { store.theme = k } label: { Text(label).font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(store.theme == k ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(store.theme == k ? soft : fieldBg).clipShape(Capsule()) } } }
        }
        DshCard(dark: dark) {
            Text("DeepSeek Harness 6.1.1 · iOS 原生版").font(.custom("SourceHanSansCN-Regular", size: 16)).foregroundStyle(text)
            Text("SwiftUI 原生界面，无 WebView、无 Node.js 服务；思源黑体随包内置。不包含关机、重启、睡眠、休眠或锁屏。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted)
            Button { exit(0) } label: { Text("退出软件").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(dark ? Color(dshHex: 0x1B1E26) : .white).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 16).stroke(dark ? Color(dshHex: 0x2C313E) : Color(dshHex: 0xE4E7EF))) }
        }
    }

    private func send() async {
        let prompt = input.trimmingCharacters(in: .whitespacesAndNewlines)
        if prompt.isEmpty || sending { return }
        if store.key.trimmingCharacters(in: .whitespaces).isEmpty { status = "请先在「我的」页填写 API Key"; tab = 2; return }
        input = ""; status = ""; sending = true
        var list = store.messages; list.append(DshMsg(role: "user", content: prompt)); list.append(DshMsg(role: "assistant", content: "正在思考…")); store.setMessages(list)
        let model = store.custom.trimmingCharacters(in: .whitespaces).isEmpty ? dshModels[min(store.model, dshModels.count - 1)].1 : store.custom
        var msgs: [[String: String]] = Array(list.dropLast().suffix(20)).map { ["role": $0.role, "content": $0.content] }
        if !store.notes.isEmpty { let ctx = store.notes.map { "\($0.k): \($0.v)" }.joined(separator: "\n"); msgs.insert(["role": "system", "content": "【Fusion 共享上下文】\n" + ctx + "\n【调度策略】" + policies[min(store.policy, policies.count - 1)]], at: max(0, msgs.count - 1)) }
        if !store.memories.isEmpty { msgs.insert(["role": "system", "content": "【长期记忆】\n" + store.memories.map { "- \($0)" }.joined(separator: "\n")], at: 0) }
        guard let url = URL(string: store.base.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + "/chat/completions") else { status = "API 地址无效"; sending = false; return }
        var req = URLRequest(url: url); req.httpMethod = "POST"; req.timeoutInterval = 95
        req.setValue("application/json", forHTTPHeaderField: "Content-Type"); req.setValue("Bearer \(store.key)", forHTTPHeaderField: "Authorization")
        req.httpBody = try? JSONSerialization.data(withJSONObject: ["model": model, "messages": msgs, "stream": false])
        do {
            let (data, resp) = try await URLSession.shared.data(for: req)
            let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
            var reply = ""
            if code == 200, let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any], let choices = obj["choices"] as? [[String: Any]], let msg = choices.first?["message"] as? [String: Any], let content = msg["content"] as? String { reply = content }
            else { reply = "请求失败 HTTP \(code)：\(String(data: data.prefix(300), encoding: .utf8) ?? "")" }
            var updated = store.messages; if !updated.isEmpty { updated[updated.count - 1].content = reply }; store.setMessages(updated)
        } catch { status = "网络错误：\(error.localizedDescription)" }
        sending = false
    }
}
