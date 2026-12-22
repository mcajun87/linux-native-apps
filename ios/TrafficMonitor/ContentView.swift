import SwiftUI
import Darwin

struct NetSample { var rx: UInt64 = 0; var tx: UInt64 = 0 }
func readNetBytes() -> NetSample {
    var out = NetSample()
    var ifaddr: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&ifaddr) == 0, let first = ifaddr else { return out }
    defer { freeifaddrs(ifaddr) }
    var ptr: UnsafeMutablePointer<ifaddrs>? = first
    while let p = ptr {
        let a = p.pointee
        if let addr = a.ifa_addr, addr.pointee.sa_family == UInt8(AF_LINK), let raw = a.ifa_data {
            let d = raw.assumingMemoryBound(to: if_data.self).pointee
            out.rx += UInt64(d.ifi_ibytes); out.tx += UInt64(d.ifi_obytes)
        }
        ptr = a.ifa_next
    }
    return out
}
func readCpuTicks() -> (UInt64, UInt64) {
    var info = host_cpu_load_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<host_cpu_load_info_data_t>.size / MemoryLayout<integer_t>.size)
    let r = withUnsafeMutablePointer(to: &info) { ptr -> kern_return_t in
        ptr.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { host_statistics(mach_host_self(), HOST_CPU_LOAD_INFO, $0, &count) }
    }
    if r != KERN_SUCCESS { return (0, 0) }
    let user = UInt64(info.cpu_ticks.0) + UInt64(info.cpu_ticks.1)
    let idle = UInt64(info.cpu_ticks.2)
    let nice = UInt64(info.cpu_ticks.3)
    return (user + idle + nice, idle)
}
func readMemory() -> (UInt64, UInt64) {
    var stats = vm_statistics64_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64_data_t>.size / MemoryLayout<integer_t>.size)
    let r = withUnsafeMutablePointer(to: &stats) { ptr -> kern_return_t in
        ptr.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { host_statistics64(mach_host_self(), HOST_VM_INFO64, $0, &count) }
    }
    let total = ProcessInfo.processInfo.physicalMemory
    if r != KERN_SUCCESS { return (total, 0) }
    let page = UInt64(vm_kernel_page_size)
    let usedPages = UInt64(stats.active_count) + UInt64(stats.wire_count) + UInt64(stats.compressor_page_count)
    let used = min(total, usedPages * page)
    return (total, used)
}
func readDisk() -> (UInt64, UInt64) {
    let url = URL(fileURLWithPath: NSHomeDirectory())
    if let v = try? url.resourceValues(forKeys: [.volumeTotalCapacityKey, .volumeAvailableCapacityForImportantUsageKey]) {
        let total = UInt64(v.volumeTotalCapacity ?? 0)
        let free = UInt64(max(0, v.volumeAvailableCapacityForImportantUsage ?? 0))
        return (total, free)
    }
    return (0, 0)
}
func fmtRate(_ bps: Double, bit: Bool) -> String {
    let b = bit ? bps * 8 : bps
    let u = bit ? ["bps", "Kbps", "Mbps", "Gbps"] : ["B/s", "KB/s", "MB/s", "GB/s"]
    var v = b; var i = 0
    while v >= 1024 && i < 3 { v /= 1024; i += 1 }
    return String(format: "%.2f %@", v, u[i])
}
func fmtBytes(_ b: UInt64) -> String {
    var v = Double(b); let u = ["B", "KB", "MB", "GB", "TB"]; var i = 0
    while v >= 1024 && i < 4 { v /= 1024; i += 1 }
    return String(format: "%.2f %@", v, u[i])
}

final class TrafficStore: ObservableObject {
    @Published var upRate = 0.0
    @Published var downRate = 0.0
    @Published var cpu = 0.0
    @Published var memTotal: UInt64 = 0
    @Published var memUsed: UInt64 = 0
    @Published var diskTotal: UInt64 = 0
    @Published var diskFree: UInt64 = 0
    @Published var dayUp: UInt64 = 0
    @Published var dayDown: UInt64 = 0
    @Published var interfaces: [(String, UInt64, UInt64)] = []
    private var last = readNetBytes()
    private var lastTime = Date()
    private var cpuTotal: UInt64 = 0
    private var cpuIdle: UInt64 = 0
    private let dayKey: String
    init() {
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd"; dayKey = f.string(from: Date())
        dayUp = UInt64(UserDefaults.standard.double(forKey: "dayUp_\(dayKey)"))
        dayDown = UInt64(UserDefaults.standard.double(forKey: "dayDown_\(dayKey)"))
        last = readNetBytes(); _ = readCpuTicks()
    }
    func sample() {
        let s = readNetBytes(); let now = Date(); let dt = max(0.2, now.timeIntervalSince(lastTime))
        if s.rx >= last.rx { let d = s.rx - last.rx; downRate = Double(d) / dt; dayDown += d }
        if s.tx >= last.tx { let d = s.tx - last.tx; upRate = Double(d) / dt; dayUp += d }
        last = s; lastTime = now
        let (t, i) = readCpuTicks()
        if cpuTotal > 0 && t > cpuTotal { let dtk = t - cpuTotal; let dik = i >= cpuIdle ? i - cpuIdle : 0; cpu = dtk > 0 ? Double(dtk - min(dtk, dik)) * 100 / Double(dtk) : 0 }
        cpuTotal = t; cpuIdle = i
        let (mt, mu) = readMemory(); memTotal = mt; memUsed = mu
        let (dt_, df) = readDisk(); diskTotal = dt_; diskFree = df
        UserDefaults.standard.set(Double(dayUp), forKey: "dayUp_\(dayKey)"); UserDefaults.standard.set(Double(dayDown), forKey: "dayDown_\(dayKey)")
        var list: [(String, UInt64, UInt64)] = []
        var ifaddr: UnsafeMutablePointer<ifaddrs>?
        if getifaddrs(&ifaddr) == 0, let first = ifaddr {
            defer { freeifaddrs(ifaddr) }
            var ptr: UnsafeMutablePointer<ifaddrs>? = first
            while let p = ptr {
                let a = p.pointee
                if let addr = a.ifa_addr, addr.pointee.sa_family == UInt8(AF_LINK), (Int32(a.ifa_flags) & IFF_UP) != 0, (Int32(a.ifa_flags) & IFF_LOOPBACK) == 0, let raw = a.ifa_data {
                    let d = raw.assumingMemoryBound(to: if_data.self).pointee
                    let name = String(cString: a.ifa_name)
                    if !name.hasPrefix("awdl") && !name.hasPrefix("llw") && !name.hasPrefix("utun") { list.append((name, UInt64(d.ifi_ibytes), UInt64(d.ifi_obytes))) }
                }
                ptr = a.ifa_next
            }
        }
        interfaces = list
    }
    func resetToday() { dayUp = 0; dayDown = 0; UserDefaults.standard.set(0.0, forKey: "dayUp_\(dayKey)"); UserDefaults.standard.set(0.0, forKey: "dayDown_\(dayKey)"); last = readNetBytes() }
}

extension Color { init(tmHex: UInt) { self.init(red: Double((tmHex >> 16) & 0xff) / 255, green: Double((tmHex >> 8) & 0xff) / 255, blue: Double(tmHex & 0xff) / 255) } }
struct TmCard<Content: View>: View {
    let dark: Bool; @ViewBuilder var content: () -> Content
    var body: some View {
        VStack(alignment: .leading, spacing: 10, content: content).padding(16).frame(maxWidth: .infinity, alignment: .leading)
            .background(dark ? Color(tmHex: 0x1A1F29) : Color.white).clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(dark ? Color(tmHex: 0x2B3240) : Color(tmHex: 0xE3E7EF), lineWidth: 1))
    }
}
struct InfoRow: View { let k: String; let v: String; let dark: Bool; var body: some View { HStack { Text(k).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(dark ? Color(tmHex: 0x9AA3B2) : Color(tmHex: 0x6B7280)); Spacer(); Text(v).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(dark ? Color(tmHex: 0xF1F4F9) : Color(tmHex: 0x181A20)) }.padding(.vertical, 5) } }

struct ContentView: View {
    @StateObject private var store = TrafficStore()
    @AppStorage("dark") private var darkPref = true
    @AppStorage("unitBit") private var unitBit = false
    @AppStorage("showCpu") private var showCpu = true
    @AppStorage("showMem") private var showMem = true
    @AppStorage("showDisk") private var showDisk = true
    @AppStorage("interval") private var interval = 1
    @State private var tab = 0
    private let timer = Timer.publish(every: 1, on: .main, in: .common).autoconnect()
    private var dark: Bool { darkPref }
    private var bg: Color { dark ? Color(tmHex: 0x0F1218) : Color(tmHex: 0xF5F7FB) }
    private var text: Color { dark ? Color(tmHex: 0xF1F4F9) : Color(tmHex: 0x181A20) }
    private var muted: Color { dark ? Color(tmHex: 0x9AA3B2) : Color(tmHex: 0x6B7280) }
    private var accent: Color { Color(tmHex: dark ? 0x9DBBFF : 0x1668FF) }
    private var soft: Color { Color(tmHex: dark ? 0x1F2D4D : 0xE3ECFF) }
    private var fieldBg: Color { dark ? Color(tmHex: 0x222836) : Color(tmHex: 0xF3F5FA) }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("流").font(.custom("SourceHanSansCN-Regular", size: 17)).foregroundStyle(.white).frame(width: 36, height: 36).background(accent).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                Text("流量监控").font(.custom("SourceHanSansCN-Regular", size: 20)).foregroundStyle(text)
                Spacer()
                Button(dark ? "浅色" : "深色") { darkPref.toggle() }.font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(accent).padding(.horizontal, 14).padding(.vertical, 8).background(soft).clipShape(Capsule())
            }.padding(.horizontal, 18).padding(.top, 8).padding(.bottom, 8)
            ScrollView { VStack(alignment: .leading, spacing: 12) { if tab == 0 { homeView } else if tab == 1 { netView } else { settingsView } }.padding(16) }
            HStack(spacing: 6) {
                ForEach(Array([("gauge", "概览"), ("arrow.up.arrow.down", "网络"), ("gearshape", "设置")].enumerated()), id: \.offset) { i, item in
                    Button { tab = i } label: { VStack(spacing: 4) { Image(systemName: item.0).font(.system(size: 16, weight: .semibold)); Text(item.1).font(.custom("SourceHanSansCN-Regular", size: 11)) }.foregroundStyle(tab == i ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 9).background(tab == i ? soft : Color.clear).clipShape(Capsule()) }
                }
            }.padding(.horizontal, 12).padding(.vertical, 8).background(dark ? Color(tmHex: 0x1A1F29) : .white).clipShape(Capsule()).overlay(Capsule().stroke(dark ? Color(tmHex: 0x2B3240) : Color(tmHex: 0xE3E7EF), lineWidth: 1)).padding(.horizontal, 14).padding(.bottom, 10)
        }.background(bg.ignoresSafeArea()).onReceive(timer) { _ in store.sample() }
    }

    @ViewBuilder private var homeView: some View {
        TmCard(dark: dark) {
            Text("实时网速").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(muted)
            HStack {
                VStack(alignment: .leading, spacing: 4) { Text("↑ 上传").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(accent); Text(fmtRate(store.upRate, bit: unitBit)).font(.custom("SourceHanSansCN-Regular", size: 23)).foregroundStyle(text) }
                Spacer()
                VStack(alignment: .leading, spacing: 4) { Text("↓ 下载").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(accent); Text(fmtRate(store.downRate, bit: unitBit)).font(.custom("SourceHanSansCN-Regular", size: 23)).foregroundStyle(text) }
            }
        }
        HStack(spacing: 10) {
            TmCard(dark: dark) { Text("今日上传").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted); Text(fmtBytes(store.dayUp)).font(.custom("SourceHanSansCN-Regular", size: 20)).foregroundStyle(accent) }
            TmCard(dark: dark) { Text("今日下载").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted); Text(fmtBytes(store.dayDown)).font(.custom("SourceHanSansCN-Regular", size: 20)).foregroundStyle(accent) }
        }
        TmCard(dark: dark) {
            Text("系统状态").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            if showCpu { InfoRow(k: "CPU 占用", v: String(format: "%.1f%%", store.cpu), dark: dark) }
            if showMem { InfoRow(k: "内存占用", v: String(format: "%.1f%% · %@ / %@", store.memTotal > 0 ? Double(store.memUsed) * 100 / Double(store.memTotal) : 0, fmtBytes(store.memUsed), fmtBytes(store.memTotal)), dark: dark) }
            if showDisk { InfoRow(k: "存储空间", v: store.diskTotal > 0 ? String(format: "%.1f%% 已用", Double(store.diskTotal - store.diskFree) * 100 / Double(store.diskTotal)) : "-", dark: dark) }
        }
        TmCard(dark: dark) { Text("流量监控 2.0.0 · iOS 原生版").font(.custom("SourceHanSansCN-Regular", size: 16)).foregroundStyle(text); Text("SwiftUI 原生界面，无 WebView；数据来自 getifaddrs、host_statistics、FileManager。思源黑体随包内置，仅「退出软件」。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted) }
    }

    @ViewBuilder private var netView: some View {
        TmCard(dark: dark) {
            Text("网络接口").font(.custom("SourceHanSansCN-Regular", size: 19)).foregroundStyle(text)
            Text("活动接口累计字节数（ifi_ibytes / ifi_obytes）。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
            ForEach(Array(store.interfaces.enumerated()), id: \.offset) { _, it in
                VStack(alignment: .leading, spacing: 3) { Text("● \(it.0)").font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(accent); Text("接收 \(fmtBytes(it.1)) · 发送 \(fmtBytes(it.2))").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted) }.padding(10).frame(maxWidth: .infinity, alignment: .leading).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
        }
        TmCard(dark: dark) {
            Text("今日流量").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            InfoRow(k: "已用上传", v: fmtBytes(store.dayUp), dark: dark); InfoRow(k: "已用下载", v: fmtBytes(store.dayDown), dark: dark); InfoRow(k: "合计", v: fmtBytes(store.dayUp + store.dayDown), dark: dark)
            Button { store.resetToday() } label: { Text("重置今日统计").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
        }
    }

    @ViewBuilder private var settingsView: some View {
        TmCard(dark: dark) {
            Text("显示项").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            Toggle("CPU 占用", isOn: $showCpu).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text)
            Toggle("内存占用", isOn: $showMem).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text)
            Toggle("存储空间", isOn: $showDisk).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text)
        }
        TmCard(dark: dark) {
            Text("网速单位").font(.custom("SourceHanSansCN-Regular", size: 18)).foregroundStyle(text)
            HStack(spacing: 8) { Button { unitBit = false } label: { Text("B/s · KB/s").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(!unitBit ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 10).background(!unitBit ? soft : fieldBg).clipShape(Capsule()) }; Button { unitBit = true } label: { Text("bps · Kbps").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(unitBit ? accent : muted).frame(maxWidth: .infinity).padding(.vertical, 10).background(unitBit ? soft : fieldBg).clipShape(Capsule()) } }
        }
        TmCard(dark: dark) { Text("流量监控 2.0.0 · iOS 原生版").font(.custom("SourceHanSansCN-Regular", size: 16)).foregroundStyle(text); Text("SwiftUI 原生界面，无 WebView；不联网、无系统电源动作。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted); Button { exit(0) } label: { Text("退出软件").font(.custom("SourceHanSansCN-Regular", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) } }
    }
}
