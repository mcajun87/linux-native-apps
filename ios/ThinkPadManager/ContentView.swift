import SwiftUI

struct ContentView: View {
    @AppStorage("dark") private var dark = false
    @State private var tab = 0
    @State private var info = ""
    private let accent = Color(red: 10/255, green: 102/255, blue: 255/255)
    private let tabs = ["首页", "电池养护", "散热与性能", "硬件信息", "启动项"]
    @Environment(\.openURL) private var openURL

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(tabs.indices, id: \.self) { i in
                        Button { tab = i } label: { Text(tabs[i]).font(.subheadline.weight(.semibold)).padding(.horizontal, 14).padding(.vertical, 8).background(tab == i ? accent.opacity(0.18) : Color.primary.opacity(0.06)).foregroundStyle(tab == i ? accent : .primary).clipShape(Capsule()) }.buttonStyle(.plain)
                    } } }
                    switch tab {
                    case 0:
                        Group { VStack(alignment: .leading, spacing: 6) { Text("Lenovo ThinkPad · iOS 本地管理").font(.caption).foregroundStyle(.white.opacity(0.85)); Text("ThinkPad 电脑").font(.title.bold()).foregroundStyle(.white); Text("电池、热状态、存储与设备信息集中查看").font(.footnote).foregroundStyle(.white.opacity(0.85)) }.padding(20).frame(maxWidth: .infinity, alignment: .leading).background(LinearGradient(colors: [accent, Color(red: 0.25, green: 0.55, blue: 1)], startPoint: .topLeading, endPoint: .bottomTrailing)).clipShape(RoundedRectangle(cornerRadius: 22)) }
                        card("电池概览", batteryText())
                        card("热状态", thermalText())
                    case 1: card("电池养护", batteryText() + "\n\n省电模式：" + (ProcessInfo.processInfo.isLowPowerModeEnabled ? "已开启" : "未开启"), action: "打开系统设置") { if let u = URL(string: UIApplication.openSettingsURLString) { openURL(u) } }
                    case 2: card("散热与性能", thermalText() + "\n省电模式：" + (ProcessInfo.processInfo.isLowPowerModeEnabled ? "已开启（限制性能）" : "未开启") + "\n处理器核心：\(ProcessInfo.processInfo.processorCount) 核\n\niOS 沙盒不允许应用修改 CPU 频率/设备温控策略；本端展示系统热状态并引导系统低电量模式。")
                    case 3: card("硬件信息", hwText())
                    default: card("启动项", "iOS 没有用户层“开机启动项”管理接口，后台刷新由系统「设置 → 通用 → 后台 App 刷新」控制。\n\n本端仅共享受限的系统公开信息：\n• 物理内存：\(String(format: "%.2f", Double(ProcessInfo.processInfo.physicalMemory)/1073741824.0)) GB\n• 活跃处理器：\(ProcessInfo.processInfo.activeProcessorCount)")
                    }
                    Text("本地原生管理 · 非联网 · SwiftUI").font(.caption2).foregroundStyle(.secondary)
                }.padding(16)
            }
            .background((dark ? Color.black : Color(red: 0.96, green: 0.97, blue: 0.99)).ignoresSafeArea())
            .navigationTitle("ThinkPad 电脑管家")
            .toolbar { Button { dark.toggle() } label: { Image(systemName: dark ? "sun.max" : "moon") } }
        }.preferredColorScheme(dark ? .dark : .light)
    }
    func card(_ title: String, _ body: String, action: String? = nil, _ act: (() -> Void)? = nil) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.headline)
            Text(body).font(.system(.footnote, design: .monospaced)).lineSpacing(3).textSelection(.enabled)
            if let a = action, let f = act { Button(a, action: f).font(.footnote.bold()).padding(.horizontal, 14).padding(.vertical, 8).background(accent).foregroundStyle(.white).clipShape(Capsule()) }
        }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(RoundedRectangle(cornerRadius: 22).fill(Color(dark ? .secondarySystemGroupedBackground : .systemBackground))).overlay(RoundedRectangle(cornerRadius: 22).stroke(Color.primary.opacity(0.07), lineWidth: 0.5))
    }
    func batteryText() -> String {
        UIDevice.current.isBatteryMonitoringEnabled = true; let bl = UIDevice.current.batteryLevel
        let st: String; switch UIDevice.current.batteryState { case .charging: st = "充电中"; case .full: st = "已充满"; case .unplugged: st = "使用电池"; default: st = "未知" }
        return "电量：\(bl < 0 ? "不可用（模拟器/未启用）" : "\(Int(bl * 100))%") · 状态：\(st)\n电池监控：\(UIDevice.current.isBatteryMonitoringEnabled ? "已启用" : "未启用")\n\n说明：iOS 不开放电池健康/充电阈值设置，应用无法限制 80% 充电。"
    }
    func thermalText() -> String {
        let s: String; switch ProcessInfo.processInfo.thermalState { case .nominal: s = "正常"; case .fair: s = "略高"; case .serious: s = "严重"; case .critical: s = "临界"; @unknown default: s = "未知" }
        return "系统热状态：\(s)\n低电量模式：\(ProcessInfo.processInfo.isLowPowerModeEnabled ? "已开启" : "未开启")"
    }
    func hwText() -> String {
        let d = UIDevice.current; let p = ProcessInfo.processInfo; let u = URL(fileURLWithPath: NSHomeDirectory())
        let vals = try? u.resourceValues(forKeys: [.volumeTotalCapacityKey, .volumeAvailableCapacityForImportantUsageKey])
        return "设备：\(d.model) · \(d.name)\n系统：\(d.systemName) \(d.systemVersion)\nCPU 核心：\(p.processorCount)（活跃 \(p.activeProcessorCount)）\n物理内存：\(String(format: "%.2f", Double(p.physicalMemory)/1073741824.0)) GB\n存储：总计 \(String(format: "%.1f", Double(vals?.volumeTotalCapacity ?? 0)/1073741824.0)) GB · 可用约 \(String(format: "%.1f", Double(vals?.volumeAvailableCapacityForImportantUsage ?? 0)/1073741824.0)) GB\n已运行：\(Int(p.systemUptime/60)) 分钟"
    }
}
