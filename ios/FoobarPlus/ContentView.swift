import SwiftUI
import AVFoundation
import UniformTypeIdentifiers

struct AudioPicker: UIViewControllerRepresentable {
    var cb: ([URL]) -> Void
    func makeCoordinator() -> C { C(cb) }
    func makeUIViewController(context: Context) -> UIDocumentPickerViewController { let p = UIDocumentPickerViewController(forOpeningContentTypes: [.audio], asCopy: true); p.allowsMultipleSelection = true; p.delegate = context.coordinator; return p }
    func updateUIViewController(_ v: UIDocumentPickerViewController, context: Context) {}
    class C: NSObject, UIDocumentPickerDelegate { let cb: ([URL]) -> Void; init(_ cb: @escaping ([URL]) -> Void) { self.cb = cb }
        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { cb(urls) } }
}
struct Track: Identifiable { let id = UUID(); let url: URL; let title: String; let artist: String; let fmt: String; let dur: Double }

final class PlayerModel: NSObject, ObservableObject, AVAudioPlayerDelegate {
    @Published var tracks: [Track] = []
    @Published var idx = -1
    @Published var playing = false
    @Published var pos: Double = 0
    @Published var dur: Double = 0
    @Published var status = "点击“添加音频”选择 MP3/FLAC/WAV/M4A 等系统可解码文件。"
    private var player: AVAudioPlayer?
    var onTick: (() -> Void)?
    func add(_ urls: [URL]) {
        for u in urls {
            let a = try? AVAudioPlayer(contentsOf: u); let dur = a?.duration ?? 0
            let asset = AVURLAsset(url: u); var title = u.deletingPathExtension().lastPathComponent; var artist = "未知艺术家"
            for item in asset.commonMetadata { if item.commonKey == .commonKeyTitle, let s = item.stringValue { title = s }; if item.commonKey == .commonKeyArtist, let s = item.stringValue { artist = s } }
            tracks.append(Track(url: u, title: title, artist: artist, fmt: u.pathExtension.uppercased(), dur: dur))
        }
        if idx < 0 && !tracks.isEmpty { play(0) } else { onTick?() }
    }
    func play(_ i: Int) {
        guard !tracks.isEmpty else { return }; let n = tracks.count; idx = ((i % n) + n) % n; let t = tracks[idx]
        do { player = try AVAudioPlayer(contentsOf: t.url); player?.delegate = self; player?.prepareToPlay(); player?.play(); playing = true; dur = player?.duration ?? t.dur; pos = 0; status = "▶ 正在播放：\(t.title)" } catch { status = "无法播放：\(error.localizedDescription)"; playing = false }
    }
    func toggle() { guard let p = player else { if !tracks.isEmpty { play(0) }; return }; if p.isPlaying { p.pause(); playing = false; status = "⏸ 已暂停" } else { p.play(); playing = true; status = "▶ 正在播放" } }
    func stop() { player?.stop(); player?.currentTime = 0; playing = false; pos = 0; status = "⏹ 已停止" }
    func seek(_ v: Double) { player?.currentTime = v; pos = v }
    func refresh() { if let p = player { pos = p.currentTime; dur = p.duration } }
    func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) { play(idx + 1) }
}
struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @StateObject private var m = PlayerModel()
    @State private var showPicker = false
    private let accent = Color(red: 47/255, green: 140/255, blue: 255/255)
    private let timer = Timer.publish(every: 0.5, on: .main, in: .common).autoconnect()
    var body: some View {
        NavigationStack {
            VStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(m.idx >= 0 && m.idx < m.tracks.count ? m.tracks[m.idx].title : "未播放").font(.title3.bold()).lineLimit(1)
                    Text(m.idx >= 0 && m.idx < m.tracks.count ? "\(m.tracks[m.idx].artist) · \(m.tracks[m.idx].fmt)" : "选择音频文件加入播放列表").font(.caption).foregroundStyle(.secondary)
                    Slider(value: Binding(get: { m.pos }, set: { m.seek($0) }), in: 0...max(m.dur, 0.1)).tint(accent)
                    HStack { Text(mmss(m.pos)); Spacer(); Text(mmss(m.dur)) }.font(.caption2).foregroundStyle(.secondary)
                    HStack(spacing: 8) {
                        ctl("＋ 添加") { showPicker = true }; ctl("⏮") { m.play(m.idx - 1) }; ctl("▶/⏸") { m.toggle() }; ctl("⏭") { m.play(m.idx + 1) }; ctl("⏹") { m.stop() }
                    }
                }.padding(16).background(RoundedRectangle(cornerRadius: 22).fill(Color(dark ? UIColor(red: 0.11, green: 0.18, blue: 0.32, alpha: 1) : .systemBackground)))
                Text(m.status).font(.caption).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
                ScrollView {
                    VStack(spacing: 4) {
                        ForEach(Array(m.tracks.enumerated()), id: \.element.id) { i, t in
                            Button { m.play(i) } label: { HStack { Text(i == m.idx ? "▶" : "♪"); Text(t.title).lineLimit(1); Spacer(); Text("\(t.fmt) · \(mmss(t.dur))").font(.caption2).foregroundStyle(.secondary) } .padding(10).background(RoundedRectangle(cornerRadius: 12).fill(i == m.idx ? accent.opacity(0.22) : Color.primary.opacity(0.05))) }.buttonStyle(.plain)
                        }
                    }.padding(10).background(RoundedRectangle(cornerRadius: 20).fill(Color(dark ? .secondarySystemBackground : .systemBackground)))
                }
            }.padding(16)
            .background((dark ? Color.black : Color(red: 0.95, green: 0.96, blue: 0.98)).ignoresSafeArea())
            .navigationTitle("foobar2000 Plus")
            .toolbar { Button { dark.toggle() } label: { Image(systemName: dark ? "sun.max" : "moon") } }
            .sheet(isPresented: $showPicker) { AudioPicker { urls in m.add(urls) } }
            .onReceive(timer) { _ in m.refresh() }
        }.preferredColorScheme(dark ? .dark : .light)
    }
    func ctl(_ s: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Text(s).font(.footnote.bold()).padding(.vertical, 9).frame(maxWidth: .infinity).background(accent).foregroundStyle(.white).clipShape(RoundedRectangle(cornerRadius: 12)) }.buttonStyle(.plain)
    }
    func mmss(_ s: Double) -> String { let t = max(0, Int(s)); return String(format: "%d:%02d", t / 60, t % 60) }
}
