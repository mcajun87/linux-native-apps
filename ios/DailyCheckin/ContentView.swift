import SwiftUI

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @AppStorage("date") private var date = ""
    @AppStorage("done") private var doneRaw = ""
    @AppStorage("log") private var logRaw = ""
    @State private var tab = 0
    private let apps: [(String,String)] = [("Trae CN","每日签到领积分"),("Tuanjie Cowork","协作签到"),("WorkBuddy","气泡签到"),("豆包","每日签到"),("Qoder CN","10:05 后可签到")]
    private let accent = Color(red: 0.247, green: 0.725, blue: 0.314)
    private let blue = Color(red: 0.345, green: 0.651, blue: 1.0)
    private var bg: Color { dark ? Color(red: 0.06, green: 0.075, blue: 0.095) : Color(red: 0.95, green: 0.96, blue: 0.97) }
    private var cardBg: Color { dark ? Color(red: 0.09, green: 0.114, blue: 0.141) : .white }
    private var text: Color { dark ? Color(red: 0.902, green: 0.929, blue: 0.953) : Color(red: 0.1, green: 0.13, blue: 0.2) }
    private var muted: Color { dark ? Color(red: 0.545, green: 0.58, blue: 0.62) : Color(red: 0.4, green: 0.45, blue: 0.52) }
    private var today: String { let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd"; return f.string(from: Date()) }
    private var done: Set<String> { Set(doneRaw.split(separator: ",").map(String.init)) }

    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { Text("✓").foregroundColor(.white).padding(8).background(accent).clipShape(RoundedRectangle(cornerRadius: 10)); Text("每日签到控制台").font(.system(size: 22, weight: .bold)).foregroundColor(text); Spacer() }
                    Text("daily_checkin · \(today) · iOS 原生版 1.0.0").font(.system(size: 12)).foregroundColor(muted)
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(["今日签到","运行日志","关于"], id: \.self) { t in Button(t) { tab = ["今日签到","运行日志","关于"].firstIndex(of: t) ?? 0 }.font(.system(size: 13, weight: .semibold)).foregroundColor(tab == ["今日签到","运行日志","关于"].firstIndex(of: t) ? blue : muted).padding(.horizontal, 14).padding(.vertical, 8).background(cardBg).clipShape(Capsule()) } } }
                    if date != today { EmptyView().onAppear { date = today; doneRaw = "" } }
                    if tab == 0 {
                        card("今日进度 \(done.count)/\(apps.count)", "已签到：\(done.isEmpty ? "暂无" : done.joined(separator: "、"))")
                        ForEach(apps, id: \.0) { name, note in
                            VStack(alignment: .leading, spacing: 8) {
                                HStack { Text(name).font(.system(size: 16, weight: .bold)).foregroundColor(text); Spacer(); Text(done.contains(name) ? "已签到" : "未签到").font(.system(size: 12)).foregroundColor(done.contains(name) ? accent : muted) }
                                Text(note).font(.system(size: 12)).foregroundColor(muted)
                                Button(done.contains(name) ? "取消签到" : "标记已签到") { toggle(name) }.font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 9).background(done.contains(name) ? Color.gray : accent).clipShape(RoundedRectangle(cornerRadius: 12))
                            }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        }
                        card("快捷操作", "一键将全部平台标记为已签到（仅记录）。", button: "全部标记签到") { doneRaw = apps.map { $0.0 }.joined(separator: ","); appendLog("全部标记签到（\(apps.count) 项）") }
                    } else if tab == 1 {
                        card("运行日志", logRaw.isEmpty ? "暂无记录" : logRaw, button: "清空日志") { logRaw = "" }
                    } else {
                        card("每日签到 · iOS 原生版", "纯 SwiftUI 原生界面，无 WebView。功能：5 个平台每日签到清单、按日期自动重置、进度统计与本地日志。\n\n本端为离线签到记录管理工具，不含浏览器自动化/CDP，不自动登录第三方平台。仅提供 SwiftUI 源码，需在 macOS + Xcode 签名编译。")
                    }
                }.padding(16)
            }
        }
    }
    private func card(_ t: String, _ b: String, button: String? = nil, action: (() -> Void)? = nil) -> some View {
        VStack(alignment: .leading, spacing: 8) { Text(t).font(.system(size: 16, weight: .bold)).foregroundColor(text); Text(b).font(.system(size: 13)).foregroundColor(muted).fixedSize(horizontal: false, vertical: true); if let bt = button, let a = action { Button(bt, action: a).font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 10).background(blue).clipShape(RoundedRectangle(cornerRadius: 12)) } }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
    }
    private func toggle(_ name: String) { var s = done; if s.contains(name) { s.remove(name); appendLog("取消 \(name)") } else { s.insert(name); appendLog("已签到 \(name)") }; doneRaw = s.sorted().joined(separator: ",") }
    private func appendLog(_ s: String) { logRaw = "\(today) \(s)\n" + logRaw }
}
