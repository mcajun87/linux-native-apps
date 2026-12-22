import SwiftUI
import UIKit

private let webURL = "https://www.doubao.com/download/"

final class Store: ObservableObject {
    @AppStorage("dark") var dark = false
    @AppStorage("history") var historyRaw = ""
    var history: [String] { historyRaw.split(separator: "\n").map(String.init) }
    func addHistory() {
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd HH:mm"
        var list = history
        list.insert("\(f.string(from: Date()))  已在系统浏览器打开", at: 0)
        historyRaw = list.prefix(30).joined(separator: "\n")
    }
    func clear() { historyRaw = "" }
}

struct Card<Content: View>: View {
    let dark: Bool
    @ViewBuilder var content: () -> Content
    var body: some View {
        VStack(alignment: .leading, spacing: 10, content: content)
            .padding(18)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(dark ? Color(hex: 0x1A1A20) : Color.white)
            .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1))
    }
}

extension Color {
    init(hex: UInt) {
        self.init(red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255, blue: Double(hex & 0xff) / 255)
    }
}

struct ContentView: View {
    @StateObject private var store = Store()
    @State private var tab = 0
    @State private var message = ""
    @Environment(\.colorScheme) private var systemScheme

    private var dark: Bool { store.dark }
    private var bg: Color { dark ? Color(hex: 0x0F0F13) : Color(hex: 0xF5F5F9) }
    private var card: Color { dark ? Color(hex: 0x1A1A20) : .white }
    private var text: Color { dark ? Color(hex: 0xF2F2F7) : Color(hex: 0x1B1B1F) }
    private var muted: Color { dark ? Color(hex: 0xA0A0AD) : Color(hex: 0x6F6F7A) }
    private var accent: Color { Color(hex: dark ? 0xB39CFF : 0x6848D8) }
    private var soft: Color { Color(hex: dark ? 0x352B52 : 0xECE5FF) }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("豆").font(.system(size: 18, weight: .bold)).foregroundStyle(.white)
                    .frame(width: 36, height: 36).background(accent).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                Text("豆包官方客户端").font(.system(size: 20, weight: .bold)).foregroundStyle(text)
                Spacer()
                Button(store.dark ? "浅色" : "深色") { store.dark.toggle() }
                    .font(.system(size: 13, weight: .semibold)).foregroundStyle(accent)
                    .padding(.horizontal, 14).padding(.vertical, 8).background(soft).clipShape(Capsule())
            }.padding(.horizontal, 18).padding(.top, 12).padding(.bottom, 8)
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if tab == 0 { home } else if tab == 1 { historyView } else { about }
                }.padding(16)
            }
            HStack(spacing: 6) {
                ForEach(Array(["启动", "记录", "我的"].enumerated()), id: \.offset) { i, label in
                    Button { tab = i } label: {
                        VStack(spacing: 4) {
                            Image(systemName: i == 0 ? "globe" : (i == 1 ? "clock" : "person")).font(.system(size: 16, weight: .semibold))
                            Text(label).font(.system(size: 11, weight: i == tab ? .bold : .regular))
                        }
                        .foregroundStyle(tab == i ? accent : muted)
                        .frame(maxWidth: .infinity).padding(.vertical, 9)
                        .background(tab == i ? soft : Color.clear).clipShape(Capsule())
                    }
                }
            }.padding(.horizontal, 12).padding(.vertical, 8).background(card).clipShape(Capsule())
                .overlay(Capsule().stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1))
                .padding(.horizontal, 14).padding(.bottom, 10)
        }.background(bg.ignoresSafeArea()).preferredColorScheme(store.dark ? .dark : .light)
    }

    private var home: some View {
        VStack(alignment: .leading, spacing: 14) {
            Card(dark: dark) {
                Text("独立网页入口").font(.system(size: 12, weight: .semibold)).foregroundStyle(accent)
                    .padding(.horizontal, 10).padding(.vertical, 5).background(soft).clipShape(Capsule())
                Text("豆包官方客户端").font(.system(size: 26, weight: .bold)).foregroundStyle(text)
                Text("iOS 原生客户端入口：打开豆包官方下载页；不内嵌 WebView，与桌面版完全分开。")
                    .font(.system(size: 14)).foregroundStyle(muted)
                Text(webURL).font(.system(size: 13.5, weight: .semibold)).foregroundStyle(accent)
                    .padding(12).frame(maxWidth: .infinity, alignment: .leading).background(soft).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                Button {
                    if let u = URL(string: webURL) {
                        UIApplication.shared.open(u, options: [:]) { ok in
                            if ok { store.addHistory(); message = "已交给系统浏览器打开" } else { message = "无法打开系统浏览器" }
                        }
                    }
                } label: {
                    Text("打开官方客户端下载页").font(.system(size: 15, weight: .bold)).foregroundStyle(.white)
                        .frame(maxWidth: .infinity).padding(.vertical, 14).background(accent)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                }
                Button {
                    UIPasteboard.general.string = webURL; message = "网址已复制"
                } label: {
                    Text("复制下载页").font(.system(size: 15)).foregroundStyle(text)
                        .frame(maxWidth: .infinity).padding(.vertical, 13).background(card)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1))
                }
                if !message.isEmpty { Text(message).font(.system(size: 13)).foregroundStyle(muted) }
            }
            Card(dark: dark) {
                Text("说明").font(.system(size: 12.5, weight: .bold)).foregroundStyle(muted)
                Text("• 本应用只调用系统浏览器，不内嵌网页。\n• 不保存账号与浏览器数据，不含任何系统电源动作。")
                    .font(.system(size: 13.5)).foregroundStyle(muted)
            }
        }
    }

    private var historyView: some View {
        VStack(alignment: .leading, spacing: 12) {
            Card(dark: dark) {
                Text("最近打开记录").font(.system(size: 18, weight: .bold)).foregroundStyle(text)
                if store.history.isEmpty {
                    Text("还没有打开记录。").font(.system(size: 13.5)).foregroundStyle(muted)
                } else {
                    ForEach(store.history, id: \.self) { line in Text(line).font(.system(size: 13.5)).foregroundStyle(text) }
                }
            }
            Button { store.clear() } label: {
                Text("清空记录").font(.system(size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 13)
                    .background(card).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(dark ? Color(hex: 0x2B2B34) : Color(hex: 0xE5E5EC), lineWidth: 1))
            }
        }
    }

    private var about: some View {
        VStack(alignment: .leading, spacing: 12) {
            Card(dark: dark) {
                Text("豆包官方客户端 1.0.0").font(.system(size: 17, weight: .bold)).foregroundStyle(text)
                Text("纯原生 iOS 启动器 · 澎湃 4 / ColorOS 17 / One UI 9.5 风格\n思源黑体 Source Han Sans 已随包内置并应用。")
                    .font(.system(size: 13.5)).foregroundStyle(muted)
            }
        }
    }
}
