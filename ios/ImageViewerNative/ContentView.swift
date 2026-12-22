import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct ImgPicker: UIViewControllerRepresentable {
    var cb: (URL) -> Void
    func makeCoordinator() -> C { C(cb) }
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController { let p = UIDocumentPickerViewController(forOpeningContentTypes: [.image], asCopy: true); p.delegate = context.coordinator; return p }
    func updateUIViewController(_ v: UIDocumentPickerViewController, context: Context) {}
    class C: NSObject, UIDocumentPickerDelegate { let cb: (URL) -> Void; init(_ cb: @escaping (URL) -> Void) { self.cb = cb }
        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { if let u = urls.first { cb(u) } } }
}

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @State private var pick = false
    @State private var image: UIImage?
    @State private var name = "image"
    @State private var rot: Double = 0
    @State private var flipH = false
    @State private var flipV = false
    @State private var zoom: CGFloat = 1
    @State private var status = "尚未打开图片。支持 PNG/JPG/WebP/BMP/GIF（系统 UIImage 解码）。"
    private let accent = Color(red: 47/255, green: 140/255, blue: 255/255)

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ZStack {
                    (dark ? Color(red: 0.06, green: 0.07, blue: 0.1) : Color(red: 0.91, green: 0.93, blue: 0.95)).ignoresSafeArea(edges: .horizontal)
                    if let im = image {
                        Image(uiImage: im).resizable().scaledToFit()
                            .scaleEffect(x: (flipH ? -1 : 1) * zoom, y: (flipV ? -1 : 1) * zoom)
                            .rotationEffect(.degrees(rot))
                    } else { Text("点击右上角“打开图片”").foregroundStyle(.secondary) }
                }.frame(maxWidth: .infinity, maxHeight: .infinity).clipped()
                VStack(spacing: 10) {
                    HStack(spacing: 6) {
                        tool("↺ 左旋") { rot -= 90 }; tool("↻ 右旋") { rot += 90 }; tool("↔ 水平") { flipH.toggle() }; tool("↕ 垂直") { flipV.toggle() }
                    }
                    HStack(spacing: 8) {
                        Text("缩放 \(String(format: "%.1f", zoom))×").font(.caption).foregroundStyle(.secondary)
                        Slider(value: Binding(get: { Double(zoom) }, set: { zoom = CGFloat($0) }), in: 0.2...3).tint(accent)
                        Button { savePng() } label: { Text("另存 PNG").font(.caption.bold()).padding(.horizontal, 10).padding(.vertical, 7).background(accent).foregroundStyle(.white).clipShape(Capsule()) }
                    }
                    Text(status).font(.caption2).foregroundStyle(.secondary).lineLimit(2).padding(.horizontal, 12).frame(maxWidth: .infinity, alignment: .leading)
                }.padding(12).background(Color(dark ? .secondarySystemBackground : .systemBackground))
            }
            .navigationTitle("看图王")
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { Button { dark.toggle() } label: { Image(systemName: dark ? "sun.max" : "moon") } }
                ToolbarItem(placement: .topBarTrailing) { Button { pick = true } label: { Label("打开图片", systemImage: "photo.on.rectangle") } }
            }
            .sheet(isPresented: $pick) { ImgPicker { url in open(url) } }
        }.preferredColorScheme(dark ? .dark : .light)
    }
    func tool(_ s: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Text(s).font(.caption).padding(.vertical, 7).frame(maxWidth: .infinity).background(Color.primary.opacity(0.08)).clipShape(RoundedRectangle(cornerRadius: 10)) }.buttonStyle(.plain)
    }
    func open(_ url: URL) {
        let a = url.startAccessingSecurityScopedResource(); defer { if a { url.stopAccessingSecurityScopedResource() } }
        guard let d = try? Data(contentsOf: url), let im = UIImage(data: d) else { status = "解码失败：不支持或文件损坏"; return }
        image = im; name = url.deletingPathExtension().lastPathComponent; rot = 0; flipH = false; flipV = false; zoom = 1
        status = "已打开：\(url.lastPathComponent) · \(Int(im.size.width))×\(Int(im.size.height)) · \(d.count) 字节"
    }
    func savePng() {
        guard let im = image else { status = "请先打开图片"; return }
        var out = im
        if abs(rot.truncatingRemainder(dividingBy: 360)) > 0.1 || flipH || flipV {
            let f = im.size; let norm = Int(((rot.truncatingRemainder(dividingBy: 360)) + 360).truncatingRemainder(dividingBy: 360)); let swap = (norm == 90 || norm == 270)
            let cs = CGSize(width: swap ? f.height : f.width, height: swap ? f.width : f.height)
            let fmt = UIGraphicsImageRendererFormat(); fmt.scale = 1
            out = UIGraphicsImageRenderer(size: cs, format: fmt).image { ctx in
                let cg = ctx.cgContext; cg.translateBy(x: cs.width/2, y: cs.height/2); cg.rotate(by: CGFloat(rot * .pi / 180)); cg.scaleBy(x: flipH ? -1 : 1, y: flipV ? -1 : 1); im.draw(in: CGRect(x: -f.width/2, y: -f.height/2, width: f.width, height: f.height))
            }
        }
        guard let data = out.pngData() else { status = "PNG 编码失败"; return }
        let doc = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let dst = doc.appendingPathComponent(name + "_edited.png")
        do { try data.write(to: dst); status = "✔ 已保存：Documents/\(dst.lastPathComponent)" } catch { status = "保存失败：\(error.localizedDescription)" }
    }
}
