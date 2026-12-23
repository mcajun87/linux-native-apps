import SwiftUI

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @State private var tab = 0
    @State private var files: [String] = []
    private let pink = Color(red: 0.984, green: 0.447, blue: 0.6)
    private let modes: [(String,String,String)] = [("B 站","https://www.bilibili.com","番剧 / 国创 / 纪录片 / 电影 / 电视剧 / 综艺 / 热门 / 排行"),("网易云音乐","https://music.163.com","官方榜单 / 歌单 / 搜索 / 歌词"),("抖音","https://www.douyin.com","推荐流 / 搜索 / 本地片库"),("红果短剧","https://hongguo.com","热播榜 / 真人剧 / 漫剧 / AI 剧 / 选集"),("番茄小说","https://fanqienovel.com","推荐 / 分类 / 本地 TXT 阅读"),("微信读书","https://weread.qq.com","书架 / 阅读")]
    private var bg: Color { dark ? Color(red: 0.05, green: 0.065, blue: 0.09) : Color(red: 0.96, green: 0.96, blue: 0.97) }
    private var cardBg: Color { dark ? Color(red: 0.086, green: 0.106, blue: 0.133) : .white }
    private var text: Color { dark ? Color(red: 0.902, green: 0.929, blue: 0.953) : Color(red: 0.1, green: 0.13, blue: 0.2) }
    private var muted: Color { dark ? Color(red: 0.545, green: 0.58, blue: 0.62) : Color(red: 0.4, green: 0.45, blue: 0.52) }
    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { Text("J").font(.system(size: 18, weight: .bold)).foregroundColor(.white).padding(8).background(pink).clipShape(RoundedRectangle(cornerRadius: 10)); Text("Jvideo 影音中心").font(.system(size: 22, weight: .bold)).foregroundColor(text); Spacer() }
                    Text("v0.13.0 · iOS 原生版 · 六模式影音中心").font(.system(size: 12)).foregroundColor(muted)
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(["影音","本地媒体","关于"], id: \.self) { t in Button(t) { tab = ["影音","本地媒体","关于"].firstIndex(of: t) ?? 0 }.font(.system(size: 13, weight: .semibold)).foregroundColor(tab == ["影音","本地媒体","关于"].firstIndex(of: t) ? .white : muted).padding(.horizontal, 14).padding(.vertical, 8).background(tab == ["影音","本地媒体","关于"].firstIndex(of: t) ? pink : cardBg).clipShape(Capsule()) } } }
                    if tab == 0 {
                        card("六模式影音中心", "点击模式使用系统浏览器打开对应平台（纯 SwiftUI 原生界面，不内嵌 WebView）。")
                        ForEach(modes, id: \.0) { name, url, desc in
                            VStack(alignment: .leading, spacing: 8) { Text(name).font(.system(size: 16, weight: .bold)).foregroundColor(text); Text(desc).font(.system(size: 12)).foregroundColor(muted); if let u = URL(string: url) { Link(destination: u) { Text("打开 \(name)").font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 10).background(pink).clipShape(RoundedRectangle(cornerRadius: 12)) } } }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
                        }
                    } else if tab == 1 {
                        card("本地媒体库（App 沙盒）", files.isEmpty ? "尚未发现本地视频/音乐/文本文件。可通过「文件」App 将文件放入 Jvideo 文档目录；iOS 沙盒不允许读取其他 App 的媒体库。" : "共发现 \(files.count) 个文件", button: "重新扫描") { scan() }
                        ForEach(files, id: \.self) { f in card(f, "本地文件") }
                    } else {
                        card("Jvideo 影音中心 0.13.0 · iOS 原生版", "纯 SwiftUI 原生界面，无 WebView/网页壳。功能：六模式导航、系统浏览器打开、App 沙盒本地媒体扫描。\n\n精简说明：不含 Ubuntu 版的在线接口解析、签名、选集与下载管线。仅提供 SwiftUI 源码，Linux 无 Xcode 未编译、未真机测试。")
                    }
                }.padding(16)
            }
        }
    }
    private func card(_ t: String, _ b: String, button: String? = nil, action: (() -> Void)? = nil) -> some View {
        VStack(alignment: .leading, spacing: 8) { Text(t).font(.system(size: 16, weight: .bold)).foregroundColor(text); Text(b).font(.system(size: 13)).foregroundColor(muted).fixedSize(horizontal: false, vertical: true); if let bt = button, let a = action { Button(bt, action: a).font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 10).background(pink).clipShape(RoundedRectangle(cornerRadius: 12)) } }.padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 20))
    }
    private func scan() {
        let exts = ["mp4","mkv","mov","avi","webm","mp3","flac","wav","m4a","txt"]
        var out: [String] = []
        if let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first, let en = FileManager.default.enumerator(at: docs, includingPropertiesForKeys: nil) { for case let u as URL in en { if exts.contains(u.pathExtension.lowercased()) { out.append(u.lastPathComponent) } } }
        files = out
    }
}
