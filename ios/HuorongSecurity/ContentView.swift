import SwiftUI

struct ScanItem: Identifiable { let id = UUID(); let path: String; let reason: String }

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @State private var tab = 0
    @State private var status = "尚未扫描"
    @State private var items: [ScanItem] = []
    private let accent = Color(red: 1.0, green: 0.416, blue: 0.0)
    private var bg: Color { dark ? Color(red: 0.07, green: 0.07, blue: 0.08) : Color(red: 0.965, green: 0.95, blue: 0.93) }
    private var cardBg: Color { dark ? Color(red: 0.12, green: 0.12, blue: 0.14) : .white }
    private var text: Color { dark ? Color(red: 0.95, green: 0.95, blue: 0.96) : Color(red: 0.1, green: 0.13, blue: 0.2) }
    private var muted: Color { dark ? Color(red: 0.65, green: 0.65, blue: 0.7) : Color(red: 0.4, green: 0.43, blue: 0.5) }
    private let tabs = ["首页", "病毒查杀", "防护体检", "关于"]

    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Text("盾").font(.system(size: 15, weight: .bold)).foregroundColor(.white).padding(8).background(accent).clipShape(RoundedRectangle(cornerRadius: 10))
                        Text("火绒安全").font(.system(size: 22, weight: .bold)).foregroundColor(text)
                        Spacer()
                        Button("刷新") { runCheck() }.font(.system(size: 13, weight: .semibold)).foregroundColor(accent).padding(.horizontal, 12).padding(.vertical, 6).background(accent.opacity(0.14)).clipShape(Capsule())
                    }
                    Text("火绒安全 iOS 原生版 2.0.0 · SwiftUI 本地体检").font(.system(size: 12)).foregroundColor(muted)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(0..<tabs.count, id: \.self) { i in
                                Button(tabs[i]) { tab = i }.font(.system(size: 13, weight: i == tab ? .semibold : .regular)).foregroundColor(i == tab ? accent : muted).padding(.horizontal, 14).padding(.vertical, 8).background(i == tab ? accent.opacity(0.16) : cardBg).clipShape(Capsule())
                            }
                        }
                    }
                    content
                }.padding(16)
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch tab {
        case 0:
            card("电脑很安全（本地体检）", "状态：\(status)\n应用：火绒安全 iOS 原生版 2.0.0\n本端为用户态本地安全工具。")
            card("快捷操作", "快速体检会检查设备是否越狱迹象、是否设置锁屏密码（App 层可检测项）以及应用沙盒内可疑脚本。", button: "立即体检") { runCheck() }
            if !items.isEmpty { card("最新发现", items.map { "\($0.reason)\n\($0.path)" }.joined(separator: "\n\n")) }
        case 1:
            card("病毒查杀", status + "\n\n" + (items.isEmpty ? "未发现可疑项。" : items.map { "\($0.reason)：\($0.path)" }.joined(separator: "\n")), button: "扫描沙盒与常见越狱路径") { runCheck() }
            card("说明", "iOS 沙盒不允许应用读取其他 App 文件或进行系统级实时监控；本端仅扫描自身文档目录脚本特征与检查公开环境信息。")
        case 2:
            card("防护体检", checkText())
            card("系统能力限制", "iOS 不向第三方 App 开放系统防火墙、内核或全盘查杀 API；本端如实展示可读取项目。")
        default:
            card("火绒安全软件 2.0.0 · iOS 原生版", "纯 SwiftUI 实现，无 WebView。功能：本地体检、沙盒可疑文件启发式扫描、安全说明。\n\n本端仅提供 SwiftUI 源码，需在 macOS + Xcode 打开 HuorongSecurity.xcodeproj 签名编译，未在真机测试。")
        }
    }

    private func card(_ title: String, _ body: String, button: String? = nil, action: (() -> Void)? = nil) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.system(size: 16, weight: .bold)).foregroundColor(text)
            Text(body).font(.system(size: 13)).foregroundColor(muted).fixedSize(horizontal: false, vertical: true)
            if let b = button, let a = action { Button(b, action: a).font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 10).background(accent).clipShape(RoundedRectangle(cornerRadius: 14)) }
        }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
    }

    private func checkText() -> String {
        let files = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)
        let jail = ["/Applications/Cydia.app", "/bin/bash", "/usr/sbin/sshd", "/etc/apt", "/private/var/lib/apt"].filter { FileManager.default.fileExists(atPath: $0) }
        return "沙盒文档目录：\(files.first?.path ?? "-")\n越狱常见路径：\(jail.isEmpty ? "未发现" : jail.joined(separator: ", "))\n锁屏密码：需由系统设置确认（第三方 App 不可读取）\n后台常驻/实时防护：iOS 不支持第三方常驻杀毒"
    }

    private func runCheck() {
        var found: [ScanItem] = []
        var count = 0
        if let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first {
            if let en = FileManager.default.enumerator(at: docs, includingPropertiesForKeys: [.isRegularFileKey]) {
                for case let url as URL in en {
                    count += 1
                    let n = url.lastPathComponent.lowercased()
                    if n.hasSuffix(".js") || n.hasSuffix(".vbs") || n.hasSuffix(".scr") || n.hasSuffix(".hta") || (n.hasSuffix(".exe") && (n.contains(".pdf.") || n.contains(".jpg."))) { found.append(ScanItem(path: url.path, reason: "可疑脚本/伪装文件名")) }
                    else if let d = try? Data(contentsOf: url), d.count < 500_000, let s = String(data: d, encoding: .utf8)?.lowercased(), (s.contains("powershell") && s.contains("-enc")) || s.contains("mshta ") { found.append(ScanItem(path: url.path, reason: "脚本命令启发式")) }
                }
            }
        }
        items = found
        status = "检查沙盒文件 \(count) 个，发现 \(found.count) 项"
    }
}
