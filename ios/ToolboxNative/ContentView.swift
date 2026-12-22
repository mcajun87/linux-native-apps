import SwiftUI

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @State private var tab = 0
    @State private var log = "选择工具并点击运行。图吧工具箱 CE iOS 原生版（SwiftUI，无 WebView/RN）。"
    private let accent = Color(red: 56/255, green: 189/255, blue: 248/255)
    private let tabs = ["硬件信息", "性能跑分", "存储/电池", "工具目录"]

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) { ForEach(tabs.indices, id: \.self) { i in
                            Button { tab = i } label: { Text(tabs[i]).font(.subheadline.weight(.semibold)).padding(.horizontal, 14).padding(.vertical, 8).background(tab == i ? accent.opacity(0.28) : Color.primary.opacity(0.07)).foregroundStyle(tab == i ? accent : .primary).clipShape(Capsule()) }.buttonStyle(.plain)
                        } }
                    }
                    Button { run() } label: { Label(["🔍 读取硬件信息", "▶ 运行 CPU 跑分", "📂 刷新存储与电池", "📋 生成工具目录"][tab], systemImage: "play.fill").font(.subheadline.bold()).frame(maxWidth: .infinity).padding(.vertical, 11) }
                        .buttonStyle(.borderedProminent).tint(accent).clipShape(Capsule())
                    VStack(alignment: .leading, spacing: 8) {
                        HStack { Text(tabs[tab]).font(.headline); Spacer() }
                        Text(log).font(.system(.footnote, design: .monospaced)).lineSpacing(4).textSelection(.enabled)
                    }.padding(16).frame(maxWidth: .infinity, alignment: .leading)
                        .background(RoundedRectangle(cornerRadius: 22).fill(Color(dark ? .secondarySystemGroupedBackground : .systemBackground)))
                        .overlay(RoundedRectangle(cornerRadius: 22).stroke(Color.primary.opacity(0.08), lineWidth: 0.5))
                    Text("依据 luolangaga/tubatools CE：135 款工具目录、Fluent 深色风格；本端内置原生硬件信息、整数跑分、存储与电池概览。").font(.caption2).foregroundStyle(.secondary)
                }.padding(16)
            }
            .background((dark ? Color.black : Color(red: 0.95, green: 0.96, blue: 0.98)).ignoresSafeArea())
            .navigationTitle("图吧工具箱 CE")
            .toolbar { Button { dark.toggle() } label: { Image(systemName: dark ? "sun.max" : "moon") } }
        }.preferredColorScheme(dark ? .dark : .light)
    }
    func run() {
        if tab == 0 { log = hwInfo() } else if tab == 1 { log = bench() } else if tab == 2 { log = storageBattery() } else { log = catalog() }
    }
    func hwInfo() -> String {
        let d = UIDevice.current; let p = ProcessInfo.processInfo
        let mem = p.physicalMemory; let up = p.systemUptime
        return "设备：\(d.model) · \(d.name)\n系统：\(d.systemName) \(d.systemVersion)\n处理器核心：\(p.processorCount)（活跃 \(p.activeProcessorCount)）\n物理内存：\(String(format: "%.2f", Double(mem)/1073741824.0)) GB\n已运行：\(Int(up/3600)) 小时 \(Int(up.truncatingRemainder(dividingBy: 3600)/60)) 分钟\n逻辑核心：\(p.processorCount)"
    }
    func bench() -> String {
        let t = Date(); var x: UInt64 = 0x9e3779b97f4a7c15; var i: UInt64 = 0
        while i < 6_000_000 { x ^= i &* 0xbf58476d1ce4e5b9; x = (x << 13) | (x >> 51); x = x &* 0x94d049bb133111eb; x ^= x >> 31; i += 1 }
        let ms = max(0.001, Date().timeIntervalSince(t) * 1000)
        return "单线程整数混合基准：6,000,000 轮\n耗时：\(String(format: "%.1f", ms)) ms\n得分：\(String(format: "%.0f", 6_000_000.0 / ms * 1000.0))（越高越好）\n校验值：\(String(x, radix: 16))"
    }
    func storageBattery() -> String {
        let u = URL(fileURLWithPath: NSHomeDirectory())
        let vals = try? u.resourceValues(forKeys: [.volumeTotalCapacityKey, .volumeAvailableCapacityForImportantUsageKey])
        let total = Double(vals?.volumeTotalCapacity ?? 0) / 1073741824.0
        let avail = Double(vals?.volumeAvailableCapacityForImportantUsage ?? 0) / 1073741824.0
        UIDevice.current.isBatteryMonitoringEnabled = true
        let bl = UIDevice.current.batteryLevel; let bs: String
        switch UIDevice.current.batteryState { case .charging: bs = "充电中"; case .full: bs = "已充满"; case .unplugged: bs = "使用电池"; default: bs = "未知" }
        let doc = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        return "设备存储：总计 \(String(format: "%.1f", total)) GB · 可用约 \(String(format: "%.1f", avail)) GB\n文档目录：\(doc.path)\n电池电量：\(bl < 0 ? "不可用（模拟器/未启用）" : "\(Int(bl * 100))%") · 状态：\(bs)\n\n（iOS 沙盒限制，仅展示系统公开 API 数据）"
    }
    func catalog() -> String {
        "参考图吧工具箱 CE 分类（135 款目录）：\n• 处理器：CPU 信息、跑分、稳定性\n• 内存：容量/时序/读写测试\n• 显卡：型号/驱动/压力测试\n• 显示器：坏点/色域测试\n• 硬盘：SMART/测速/健康度\n• 主板/BIOS、网络、外设、其他\n\niOS 本端内置：硬件信息、整数跑分、存储与电池、目录摘要。桌面完整工具请在 Ubuntu / Windows 端运行。"
    }
}
