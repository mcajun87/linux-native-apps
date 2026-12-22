import SwiftUI
import UniformTypeIdentifiers

struct ZipItem: Identifiable { let id = UUID(); let name: String; let size: UInt32; let dir: Bool }

struct DocPicker: UIViewControllerRepresentable {
    var onPick: (URL) -> Void
    func makeCoordinator() -> C { C(onPick) }
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let p = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
        p.delegate = context.coordinator; p.allowsMultipleSelection = false; return p
    }
    func updateUIViewController(_ v: UIDocumentPickerViewController, context: Context) {}
    class C: NSObject, UIDocumentPickerDelegate { let cb: (URL) -> Void; init(_ cb: @escaping (URL) -> Void) { self.cb = cb }
        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { if let u = urls.first { cb(u) } } }
}

struct ContentView: View {
    @AppStorage("dark") private var dark = false
    @State private var items: [ZipItem] = []
    @State private var message = "尚未选择压缩包"
    @State private var showingPicker = false
    @State private var zipURL: URL?
    private let accent = Color(red: 10/255, green: 102/255, blue: 255/255)

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    card {
                        VStack(alignment: .leading, spacing: 10) {
                            Text("ZIP 浏览与解压").font(.headline)
                            Text("选择 ZIP / APK / JAR / DOCX 等 ZIP 容器，原生解析中央目录并列出条目。7z/RAR/TAR 请在 Ubuntu / Windows 桌面端使用内置官方 7zz 引擎。").font(.caption).foregroundStyle(.secondary)
                            HStack(spacing: 10) {
                                Button { showingPicker = true } label: { Label("选择压缩包", systemImage: "folder").frame(maxWidth: .infinity).padding(.vertical, 8) }
                                    .buttonStyle(.borderedProminent).tint(accent).clipShape(Capsule())
                                Button { extractAll() } label: { Label("解压", systemImage: "square.and.arrow.down").frame(maxWidth: .infinity).padding(.vertical, 8) }
                                    .buttonStyle(.bordered).tint(accent).clipShape(Capsule())
                            }
                            Text(message).font(.caption).foregroundStyle(accent)
                        }
                    }
                    card {
                        VStack(alignment: .leading, spacing: 0) {
                            HStack { Text("压缩包条目").font(.headline); Spacer(); Text("\(items.count) 项").font(.caption).foregroundStyle(.secondary) }
                            if items.isEmpty { Text("暂无条目").font(.subheadline).foregroundStyle(.secondary).padding(.vertical, 24) }
                            ForEach(items) { it in
                                HStack { Image(systemName: it.dir ? "folder.fill" : "doc.fill").foregroundStyle(it.dir ? accent : .secondary)
                                    Text(it.name).font(.subheadline).lineLimit(1)
                                    Spacer(); if !it.dir { Text(byteText(it.size)).font(.caption2).foregroundStyle(.secondary) } }
                                    .padding(.vertical, 7)
                                Divider()
                            }
                        }
                    }
                }.padding(16)
            }
            .background((dark ? Color.black : Color(red: 0.95, green: 0.96, blue: 0.98)).ignoresSafeArea())
            .navigationTitle("7-Zip 文件管理器")
            .toolbar { Button { dark.toggle() } label: { Image(systemName: dark ? "sun.max" : "moon") } }
            .sheet(isPresented: $showingPicker) { DocPicker { url in load(url) } }
        }.preferredColorScheme(dark ? .dark : .light)
    }
    func card<Content: View>(@ViewBuilder _ c: () -> Content) -> some View {
        c().padding(16).frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 22, style: .continuous).fill(Color(dark ? .secondarySystemGroupedBackground : .systemBackground)))
            .overlay(RoundedRectangle(cornerRadius: 22).stroke(Color.primary.opacity(0.08), lineWidth: 0.5))
    }
    func byteText(_ n: UInt32) -> String { if n < 1024 { return "\(n) B" }; return String(format: "%.1f KB", Double(n)/1024.0) }
    func load(_ url: URL) {
        let access = url.startAccessingSecurityScopedResource(); defer { if access { url.stopAccessingSecurityScopedResource() } }
        do {
            let doc = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
            let dst = doc.appendingPathComponent(url.lastPathComponent)
            if !FileManager.default.fileExists(atPath: dst.path) { try FileManager.default.copyItem(at: url, to: dst) }
            zipURL = dst
            let data = try Data(contentsOf: dst, options: .mappedIfSafe)
            items = Self.parseZip(data); message = "已读取：\(dst.lastPathComponent) · \(items.count) 个条目"
        } catch { message = "读取失败：\(error.localizedDescription)"; items = [] }
    }
    static func u16(_ d: Data, _ i: Int) -> UInt16 { return UInt16(d[i]) | (UInt16(d[i+1]) << 8) }
    static func u32(_ d: Data, _ i: Int) -> UInt32 { return UInt32(d[i]) | (UInt32(d[i+1]) << 8) | (UInt32(d[i+2]) << 16) | (UInt32(d[i+3]) << 24) }
    static func parseZip(_ d: Data) -> [ZipItem] {
        let n = d.count; if n < 22 { return [] }
        let bytes = [UInt8](d); var eocd = -1; var i = n - 22
        while i >= 0 && i >= n - 65557 { if bytes[i] == 0x50 && bytes[i+1] == 0x4b && bytes[i+2] == 0x05 && bytes[i+3] == 0x06 { eocd = i; break }; i -= 1 }
        if eocd < 0 { return [] }
        func u16(_ i: Int) -> UInt16 { return UInt16(bytes[i]) | (UInt16(bytes[i+1]) << 8) }
        func u32(_ i: Int) -> UInt32 { return UInt32(bytes[i]) | (UInt32(bytes[i+1]) << 8) | (UInt32(bytes[i+2]) << 16) | (UInt32(bytes[i+3]) << 24) }
        var count = Int(u16(eocd + 10)); var off = Int(u32(eocd + 16)); var out: [ZipItem] = []
        for _ in 0..<count {
            if off + 46 > n || bytes[off] != 0x50 || bytes[off+1] != 0x4b || bytes[off+2] != 0x01 || bytes[off+3] != 0x02 { break }
            let nl = Int(u16(off + 28)), el = Int(u16(off + 30)), cl = Int(u16(off + 32)); let size = u32(off + 24)
            if off + 46 + nl <= n {
                let name = String(bytes: bytes[(off+46)..<(off+46+nl)], encoding: .utf8) ?? String(decoding: bytes[(off+46)..<(off+46+nl)], as: UTF8.self)
                if !name.hasSuffix("/") && !name.isEmpty { out.append(ZipItem(name: name, size: size, dir: name.hasSuffix("/"))) }
            }
            off += 46 + nl + el + cl
        }
        return Array(out.prefix(500))
    }
    func extractAll() {
        // iOS 无系统级 7z CLI；仅把压缩包保留在 App Documents 供“文件”App 分享给其他解压工具。
        guard let z = zipURL else { message = "请先选择压缩包"; return }
        _ = z; message = "压缩包已保存在应用 Documents 目录，可在“文件”App 中查看或分享。"
    }
}
