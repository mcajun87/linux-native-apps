import SwiftUI
import Security

let models: [(String, String)] = [
    ("DeepSeek V4.1 Flash", "deepseek-v4-1-flash-261214"),
    ("DeepSeek V4 Pro", "deepseek-v4-pro-ga-260813"),
    ("豆包 2.2 Turbo", "doubao-seed-2-2-turbo-261215"),
    ("豆包 2.1 Pro", "doubao-seed-2-1-pro-260915"),
    ("豆包 2.1 Lite", "doubao-seed-2-1-lite-260915"),
    ("GLM 5.4", "glm-5-4-261123"),
    ("Kimi K3.1 Pro", "kimi-k3-1-pro-261024"),
]

struct Msg: Codable, Identifiable {
    var id = UUID()
    var role: String
    var content: String
}

func keychainGet() -> String {
    let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.doubao.native", kSecAttrAccount as String: "api_key", kSecReturnData as String: true, kSecMatchLimit as String: kSecMatchLimitOne]
    var item: CFTypeRef?
    if SecItemCopyMatching(q as CFDictionary, &item) == errSecSuccess, let d = item as? Data { return String(data: d, encoding: .utf8) ?? "" }
    return ""
}
func keychainSet(_ v: String) {
    SecItemDelete([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.doubao.native", kSecAttrAccount as String: "api_key"] as CFDictionary)
    if !v.isEmpty { _ = SecItemAdd([kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.doubao.native", kSecAttrAccount as String: "api_key", kSecValueData: v.data(using: .utf8) ?? Data()] as CFDictionary, nil) }
}

final class Store: ObservableObject {
    @AppStorage("dark") var dark = true
    @AppStorage("base") var base = "https://ark.cn-beijing.volces.com/api/v3"
    @AppStorage("model") var model = 0
    @AppStorage("messages") var messagesRaw = "[]"
    @AppStorage("memories") var memoriesRaw = "[]"
    @AppStorage("theme") var theme = "system"
    @Published var key = keychainGet()
    func saveKey(_ k: String) { key = k; keychainSet(k) }
    var messages: [Msg] { (try? JSONDecoder().decode([Msg].self, from: Data(messagesRaw.utf8))) ?? [] }
    func setMessages(_ m: [Msg]) { if let d = try? JSONEncoder().encode(m), let s = String(data: d, encoding: .utf8) { messagesRaw = s } }
    var memories: [String] { (try? JSONDecoder().decode([String].self, from: Data(memoriesRaw.utf8))) ?? [] }
    func setMemories(_ m: [String]) { if let d = try? JSONEncoder().encode(m), let s = String(data: d, encoding: .utf8) { memoriesRaw = s } }
}

extension Color {
    init(hex: UInt) { self.init(red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255, blue: Double(hex & 0xff) / 255) }
}

struct Card<Content: View>: View {
    let dark: Bool
    @ViewBuilder var content: () -> Content
    var body: some View {
        VStack(alignment: .leading, spacing: 10, content: content)
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(dark ? Color(hex: 0x1A1A20) : Color.white)
            .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1))
    }
}

struct ContentView: View {
    @StateObject private var store = Store()
    @Environment(\.colorScheme) private var scheme
    @State private var tab = 0
    @State private var input = ""
    @State private var sending = false
    @State private var status = ""
    @State private var memInput = ""
    @State private var keyDraft = ""
    @State private var baseDraft = ""
    private var dark: Bool { store.theme == "system" ? scheme == .dark : store.theme == "dark" }
    private var bg: Color { dark ? Color(hex: 0x0F0F13) : Color(hex: 0xF5F5F9) }
    private var text: Color { dark ? Color(hex: 0xF2F2F7) : Color(hex: 0x1B1B1F) }
    private var muted: Color { dark ? Color(hex: 0xA0A0AD) : Color(hex: 0x6F6F7A) }
    private var accent: Color { Color(hex: dark ? 0xB39CFF : 0x6848D8) }
    private var soft: Color { Color(hex: dark ? 0x352B52 : 0xECE5FF) }
    private var white: Color { .white }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("豆").font(.custom("SourceHanSansCN-Bold", size: 17)).foregroundStyle(.white).frame(width: 36, height: 36).background(accent).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                Text("豆伴").font(.custom("SourceHanSansCN-Bold", size: 20)).foregroundStyle(text)
                Spacer()
                Button(store.theme == "dark" ? "浅色" : "深色") { store.theme = store.theme == "dark" ? "light" : "dark" }
                    .font(.custom("SourceHanSansCN-Bold", size: 13)).foregroundStyle(accent).padding(.horizontal, 14).padding(.vertical, 8).background(soft).clipShape(Capsule())
            }.padding(.horizontal, 18).padding(.top, 8).padding(.bottom, 8)
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    if tab == 0 { chatView } else if tab == 1 { modelView } else { meView }
                }.padding(16)
            }
            HStack(spacing: 6) {
                ForEach(Array([("bubble.left.and.bubble.right", "对话"), ("sparkles", "模型"), ("person", "我的")].enumerated()), id: \.offset) { i, item in
                    Button { tab = i } label: {
                        VStack(spacing: 4) {
                            Image(systemName: item.0).font(.system(size: 16, weight: .semibold))
                            Text(item.1).font(.custom("SourceHanSansCN-Regular", size: 11))
                        }.foregroundStyle(tab == i ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(tab == i ? soft : Color.clear).clipShape(Capsule())
                    }
                }
            }.padding(.horizontal, 12).padding(.vertical, 8).background(dark ? Color(hex: 0x1A1A20) : .white).clipShape(Capsule())
                .overlay(Capsule().stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1)).padding(.horizontal, 14).padding(.bottom, 10)
        }.background(bg.ignoresSafeArea()).onAppear { keyDraft = store.key; baseDraft = store.base }
    }

    @ViewBuilder private var chatView: some View {
        Card(dark: dark) {
            Text("工作对话").font(.custom("SourceHanSansCN-Bold", size: 19)).foregroundStyle(text)
            Text("模型：\(models[min(store.model, models.count - 1)].0) · 火山方舟兼容接口").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
        }
        Card(dark: dark) {
            TextEditor(text: $input).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text).frame(minHeight: 90).scrollContentBackground(.hidden).overlay(alignment: .topLeading) { if input.isEmpty { Text("输入消息…").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(muted).padding(.top, 8).allowsHitTesting(false) } }
            HStack(spacing: 8) {
                Button { Task { await send() } } label: {
                    Text(sending ? "发送中…" : "发送").font(.custom("SourceHanSansCN-Bold", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                }.disabled(sending)
                Button { store.setMessages([]) } label: {
                    Text("清空").font(.custom("SourceHanSansCN-Bold", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(dark ? Color(hex: 0x1A1A20) : .white).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 16).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC)))
                }
            }
            if !status.isEmpty { Text(status).font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(.red) }
        }
        if store.messages.isEmpty {
            Card(dark: dark) {
                Text("有什么可以帮忙的？").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
                Text("原生 iPhone 客户端，在「我的」页填写火山方舟 API Key（保存到系统钥匙串），即可与多模型对话。").font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(muted)
            }
        }
        ForEach(store.messages) { m in
            Card(dark: dark) {
                Text(m.role == "user" ? "你" : "豆包助手").font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(accent)
                Text(m.content).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text).textSelection(.enabled)
            }
        }
    }

    @ViewBuilder private var modelView: some View {
        Card(dark: dark) {
            Text("模型选择").font(.custom("SourceHanSansCN-Bold", size: 19)).foregroundStyle(text)
            Text("点击切换模型，绑定火山方舟 Model ID。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            ForEach(Array(models.enumerated()), id: \.offset) { i, m in
                Button { store.model = i } label: {
                    VStack(alignment: .leading, spacing: 3) {
                        Text((store.model == i ? "✓ " : "") + m.0).font(.custom("SourceHanSansCN-Bold", size: 14)).foregroundStyle(store.model == i ? accent : text)
                        Text(m.1).font(.custom("SourceHanSansCN-Regular", size: 11.5)).foregroundStyle(muted)
                    }.frame(maxWidth: .infinity, alignment: .leading).padding(12).background(store.model == i ? soft : (dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9))).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                }
            }
        }
    }

    @ViewBuilder private var meView: some View {
        Card(dark: dark) {
            Text("接口与账号").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
            Text("API 地址").font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(muted)
            TextField("https://ark.cn-beijing.volces.com/api/v3", text: $baseDraft).font(.custom("SourceHanSansCN-Regular", size: 13.5)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9)).clipShape(RoundedRectangle(cornerRadius: 14))
            Text("API Key").font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(muted)
            SecureField("火山方舟 API Key", text: $keyDraft).font(.custom("SourceHanSansCN-Regular", size: 13.5)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9)).clipShape(RoundedRectangle(cornerRadius: 14))
            Button { store.base = baseDraft; store.saveKey(keyDraft); status = "已保存（API Key 存入系统钥匙串）" } label: {
                Text("保存配置").font(.custom("SourceHanSansCN-Bold", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
        }
        Card(dark: dark) {
            Text("长期记忆（不限条数）").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
            Text("跨会话保存在本机；每次对话自动注入全部记忆作为系统上下文。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            HStack(spacing: 8) {
                TextField("例如：我习惯用简洁的中文回答", text: $memInput).font(.custom("SourceHanSansCN-Regular", size: 13.5)).padding(10).background(dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9)).clipShape(RoundedRectangle(cornerRadius: 14))
                Button("添加") { let v = memInput.trimmingCharacters(in: .whitespacesAndNewlines); if !v.isEmpty { store.setMemories(store.memories + [v]); memInput = "" } }.font(.custom("SourceHanSansCN-Bold", size: 13.5)).foregroundStyle(.white).padding(.horizontal, 14).padding(.vertical, 11).background(accent).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            if store.memories.isEmpty { Text("暂无长期记忆").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted) }
            ForEach(Array(store.memories.enumerated()), id: \.offset) { i, m in
                HStack { Text("• " + m).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(text); Spacer(); Button("删除") { var a = store.memories; a.remove(at: i); store.setMemories(a) }.font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(.red) }.padding(10).background(dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9)).clipShape(RoundedRectangle(cornerRadius: 14))
            }
        }
        Card(dark: dark) {
            Text("外观").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
            HStack(spacing: 6) {
                ForEach([("light", "浅色"), ("dark", "深色"), ("system", "跟随系统")], id: \.0) { k, label in
                    Button { store.theme = k } label: { Text(label).font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(store.theme == k ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(store.theme == k ? soft : (dark ? Color(hex: 0x22222A) : Color(hex: 0xF5F5F9))).clipShape(Capsule()) }
                }
            }
        }
        Card(dark: dark) {
            Text("豆伴 3.6.1 · 豆包第三方客户端（非官方）· iOS 原生版").font(.custom("SourceHanSansCN-Bold", size: 16)).foregroundStyle(text)
            Text("SwiftUI 原生界面，无 WebView；思源黑体随包内置。不包含关机、重启、睡眠、休眠或锁屏。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted)
            Button { exit(0) } label: { Text("退出软件").font(.custom("SourceHanSansCN-Bold", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(dark ? Color(hex: 0x1A1A20) : .white).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 16).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC))) }
        }
    }

    private func send() async {
        let prompt = input.trimmingCharacters(in: .whitespacesAndNewlines)
        if prompt.isEmpty || sending { return }
        if store.key.trimmingCharacters(in: .whitespaces).isEmpty { status = "请先在「我的」页填写 API Key"; tab = 2; return }
        input = ""; status = ""; sending = true
        var list = store.messages
        list.append(Msg(role: "user", content: prompt)); list.append(Msg(role: "assistant", content: "正在思考…")); store.setMessages(list)
        let model = models[min(store.model, models.count - 1)].1
        var msgs = list.dropLast().suffix(20).map { ["role": $0.role, "content": $0.content] }
        if !store.memories.isEmpty { msgs.insert(["role": "system", "content": "【长期记忆】\n" + store.memories.map { "- \($0)" }.joined(separator: "\n")], at: 0) }
        guard let url = URL(string: store.base.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + "/chat/completions") else { status = "API 地址无效"; sending = false; return }
        var req = URLRequest(url: url); req.httpMethod = "POST"; req.timeoutInterval = 75
        req.setValue("application/json", forHTTPHeaderField: "Content-Type"); req.setValue("Bearer \(store.key)", forHTTPHeaderField: "Authorization")
        req.httpBody = try? JSONSerialization.data(withJSONObject: ["model": model, "messages": msgs, "stream": false])
        do {
            let (data, resp) = try await URLSession.shared.data(for: req)
            let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
            var reply = ""
            if code == 200, let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any], let choices = obj["choices"] as? [[String: Any]], let msg = choices.first?["message"] as? [String: Any], let content = msg["content"] as? String { reply = content }
            else { reply = "请求失败 HTTP \(code)：\(String(data: data.prefix(300), encoding: .utf8) ?? "")" }
            var updated = store.messages
            if !updated.isEmpty { updated[updated.count - 1].content = reply }
            store.setMessages(updated)
        } catch { status = "网络错误：\(error.localizedDescription)" }
        sending = false
    }
}
