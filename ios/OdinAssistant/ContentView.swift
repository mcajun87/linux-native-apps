import SwiftUI

let adbCommands = "adb devices -l\nadb reboot recovery\nadb reboot bootloader\nadb reboot download\nadb install -r app.apk\nadb shell getprop ro.product.model"

func odinBytes(_ b: Int64) -> String { let u = ["B", "KB", "MB", "GB", "TB"]; var v = Double(b); var i = 0; while v >= 1024 && i < 4 { v /= 1024; i += 1 }; return String(format: "%.2f %@", v, u[i]) }

extension Color { init(oaHex: UInt) { self.init(red: Double((oaHex >> 16) & 0xff) / 255, green: Double((oaHex >> 8) & 0xff) / 255, blue: Double(oaHex & 0xff) / 255) } }
struct OaCard<Content: View>: View {
    let dark: Bool; @ViewBuilder var content: () -> Content
    var body: some View { VStack(alignment: .leading, spacing: 10, content: content).padding(16).frame(maxWidth: .infinity, alignment: .leading).background(dark ? Color(oaHex: 0x1A1F29) : .white).clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(dark ? Color(oaHex: 0x2B3240) : Color(oaHex: 0xE3E7EF), lineWidth: 1)) }
}
struct OaRow: View { let k: String; let v: String; let dark: Bool; var body: some View { HStack { Text(k).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(dark ? Color(oaHex: 0x9AA3B2) : Color(oaHex: 0x6B7280)); Spacer(); Text(v).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(dark ? Color(oaHex: 0xF1F4F9) : Color(oaHex: 0x181A20)).multilineTextAlignment(.trailing) }.padding(.vertical, 5) } }

struct ContentView: View {
    @AppStorage("dark") private var darkPref = true
    @State private var tab = 0
    @State private var copied = false
    private let device = UIDevice.current
    private let info = ProcessInfo.processInfo
    private var dark: Bool { darkPref }
    private var bg: Color { dark ? Color(oaHex: 0x0F1218) : Color(oaHex: 0xF5F7FB) }
    private var text: Color { dark ? Color(oaHex: 0xF1F4F9) : Color(oaHex: 0x181A20) }
    private var muted: Color { dark ? Color(oaHex: 0x9AA3B2) : Color(oaHex: 0x6B7280) }
    private var accent: Color { Color(oaHex: dark ? 0x9DBBFF : 0x1668FF) }
    private var soft: Color { Color(oaHex: dark ? 0x1F2D4D : 0xE3ECFF) }
    private var fieldBg: Color { dark ? Color(oaHex: 0x222836) : Color(oaHex: 0xF3F5FA) }
    private var diskLine: String {
        let u = URL(fileURLWithPath: NSHomeDirectory())
        if let v = try? u.resourceValues(forKeys: [.volumeTotalCapacityKey, .volumeAvailableCapacityForImportantUsageKey]) { return "\(odinBytes(v.volumeAvailableCapacityForImportantUsage ?? 0)) 可用 / \(odinBytes(Int64(v.volumeTotalCapacity ?? 0)))" }
        return "-"
    }
    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) { Text("搞").font(.custom("SourceHanSansCN-Regular", size: 17)).foregroundStyle(.white).frame(width: 36, height: 36).background(accent).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous)); Text("搞机助手").font(.custom("SourceHanSansCN-Regular", size: 20)).foregroundStyle(text); Spacer(); Button(dark ? "浅色" : "深色") { darkPref.toggle() }.font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(accent).padding(.horizontal, 14).padding(.vertical, 8).background(soft).clipShape(Capsule()) }.padding(.horizontal, 18).padding(.top, 8).padding(.bottom, 8)
            ScrollView { VStack(alignment: .leading, spacing: 12) { if tab == 0 { deviceView } else if tab == 1 { toolsView } else { meView } }.padding(16) }
            HStack(spacing: 6) { ForEach(Array([("iphone", "设备"), ("wrench.and.screwdriver", "工具箱"), ("person", "我的")].enumerated()), id: \.offset) { i, item in Button { tab = i } label: { VStack(spacing: 4) { Image(systemName: item.0).font(.system(size: 16, weight: .semibold)); Text(item.1).font(.custom("SourceHanSansCN-Regular", size: 11)) }.foregroundStyle(tab == i ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(tab == i ? soft : Color.clear).clipShape(Capsule()) } } }.padding(.horizontal, 12).padding(.vertical, 8).background(dark ? Color(oaHex: 0x1A1F29) : .white).clipShape(Capsule()).overlay(Capsule().stroke(dark ? Color(oaHex: 0x2B3240) : Color(oaHex: 0xE3E7EF), lineWidth: 1)).padding(.horizontal, 14).padding(.bottom, 10)
        }.background(bg.ignoresSafeArea())
    }
    @ViewBuilder private var deviceView: some View {
        OaCard(dark: dark) { Text("设备信息").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text); Text("\(device.model) · \(device.name)").font(.custom("SourceHanSansCN-Regular", size: 21)).foregroundStyle(accent); Text("\(device.systemName) \(device.systemVersion) · \(device.identifierForVendor?.uuidString ?? "-")").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted) }
        OaCard(dark: dark) { Text("系统").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text); OaRow(k: "系统版本", v: "\(device.systemName) \(device.systemVersion)", dark: dark); OaRow(k: "设备型号", v: device.model, dark: dark); OaRow(k: "逻辑核心", v: "\(info.processorCount) 核", dark: dark); OaRow(k: "物理内存", v: odinBytes(Int64(info.physicalMemory)), dark: dark); OaRow(k: "存储空间", v: diskLine, dark: dark); OaRow(k: "热状态", v: info.thermalState == .nominal ? "正常" : (info.thermalState == .fair ? "偏热" : "过热"), dark: dark) }
        OaCard(dark: dark) { Text("说明").font(.custom("SourceHanSansCN-Regular", size: 16)).foregroundStyle(text); Text("iOS 端提供设备档案与 ADB 命令参考；iOS 系统不允许第三方 App 直接执行 USB 线刷或 ADB 命令，实际 Odin4 线刷请使用 Windows / Ubuntu 桌面端。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted) }
    }
    @ViewBuilder private var toolsView: some View {
        OaCard(dark: dark) {
            Text("ADB 命令参考").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text)
            Text(adbCommands).font(.system(size: 13, design: .monospaced)).foregroundStyle(text).padding(12).frame(maxWidth: .infinity, alignment: .leading).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            Button { UIPasteboard.general.string = adbCommands; copied = true } label: { Text(copied ? "已复制" : "复制 ADB 命令").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(.white).frame(maxWidth: .infinity).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
        }
        OaCard(dark: dark) { Text("线刷检查清单").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text); ForEach(["确认固件与三星机型完全匹配（BL / AP / CP / CSC）", "备份数据：刷机通常会清除设备数据", "使用稳定数据线并保持电量充足", "电脑安装 odin4 与 60-odin4.rules USB 权限", "先执行 --check-only 校验，再确认刷入"], id: \.self) { s in HStack(alignment: .top, spacing: 8) { Text("✓").foregroundStyle(accent); Text(s).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(text) } } }
    }
    @ViewBuilder private var meView: some View {
        OaCard(dark: dark) { Text("搞机助手 1.0.0 · iOS 原生版").font(.custom("SourceHanSansCN-Regular", size: 16)).foregroundStyle(text); Text("SwiftUI 原生界面，无 WebView；无系统电源动作。仅「退出软件」。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted); Button { exit(0) } label: { Text("退出软件").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) } }
    }
}
