import SwiftUI

let dict: [String: [String]] = [
    "ni": ["你", "呢", "泥", "拟", "逆"], "hao": ["好", "号", "毫", "豪", "浩"], "wo": ["我", "握", "窝", "沃"],
    "shi": ["是", "时", "事", "十", "使", "市"], "de": ["的", "得", "地", "德"], "zhong": ["中", "种", "重", "终", "钟"],
    "guo": ["国", "过", "果", "锅"], "ren": ["人", "认", "忍", "任"], "le": ["了", "乐", "勒"],
    "zai": ["在", "再", "载", "灾"], "ma": ["吗", "妈", "马", "嘛"], "bu": ["不", "部", "步", "布"],
    "mei": ["没", "美", "每", "妹"], "you": ["有", "又", "友", "由", "游"], "he": ["和", "喝", "合", "河", "何"],
    "nihao": ["你好", "妮好"], "woshi": ["我是"], "zhongguo": ["中国"], "shijie": ["世界"], "pengyou": ["朋友"],
    "xiexie": ["谢谢"], "zaijian": ["再见"], "shouji": ["手机"], "diannao": ["电脑"], "shurufa": ["输入法"],
    "doubao": ["搜狗"], "zaoshanghao": ["早上好"]
]

struct ContentView: View {
    @AppStorage("dark") private var dark = true
    @AppStorage("pageSize") private var pageSize = 7
    @AppStorage("cloud") private var cloud = true
    @AppStorage("prediction") private var prediction = true
    @AppStorage("emoji") private var emoji = true
    @AppStorage("fuzzy") private var fuzzy = true
    @AppStorage("composed") private var composed = ""
    @AppStorage("committed") private var committed = ""
    @AppStorage("phrases") private var phrasesRaw = "[\"收到，马上处理\",\"好的，谢谢\"]"
    @State private var newPhrase = ""

    private var bg: Color { dark ? Color(red: 0.06, green: 0.07, blue: 0.09) : Color(red: 0.957, green: 0.969, blue: 1.0) }
    private var cardBg: Color { dark ? Color(red: 0.106, green: 0.118, blue: 0.149) : .white }
    private var text: Color { dark ? Color(red: 0.945, green: 0.953, blue: 0.973) : Color(red: 0.09, green: 0.137, blue: 0.239) }
    private var muted: Color { dark ? Color(red: 0.604, green: 0.631, blue: 0.69) : Color(red: 0.365, green: 0.42, blue: 0.522) }
    private var accent: Color { dark ? Color(red: 0.616, green: 0.706, blue: 1.0) : Color(red: 0.086, green: 0.408, blue: 1.0) }
    private var fieldBg: Color { dark ? Color(red: 0.133, green: 0.145, blue: 0.18) : Color(red: 0.961, green: 0.969, blue: 0.988) }
    private var border: Color { dark ? Color(red: 0.173, green: 0.192, blue: 0.243) : Color(red: 0.882, green: 0.91, blue: 0.969) }

    private var phrases: [String] { (try? JSONDecoder().decode([String].self, from: Data(phrasesRaw.utf8))) ?? [] }
    private func setPhrases(_ p: [String]) { if let d = try? JSONEncoder().encode(p), let s = String(data: d, encoding: .utf8) { phrasesRaw = s } }
    private var candidates: [String] {
        if composed.isEmpty { return [] }
        var out: [String] = []
        for p in phrases where out.count < 2 { out.append(p) }
        for w in dict[composed] ?? [] where !out.contains(w) { out.append(w) }
        if out.isEmpty { out.append(composed) }
        return Array(out.prefix(max(1, pageSize)))
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text("豆").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(.white).frame(width: 38, height: 38).background(accent).clipShape(RoundedRectangle(cornerRadius: 13, style: .continuous))
                Text("搜狗风格输入法").font(.custom("SourceHanSansCN-Bold", size: 20)).foregroundStyle(text)
                Spacer()
                Button(dark ? "浅色" : "深色") { dark.toggle() }.font(.custom("SourceHanSansCN-Bold", size: 13)).foregroundStyle(accent).padding(.horizontal, 14).padding(.vertical, 8).background(fieldBg).clipShape(Capsule())
            }.padding(.horizontal, 18).padding(.vertical, 10)
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    card {
                        Text("拼音候选体验").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
                        Text("输入拼音（如 nihao、zhongguo），点击候选上屏。iOS 端为原生设置与候选体验工具，不替换系统键盘。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
                        TextField("输入拼音，如 nihao", text: $composed).font(.custom("SourceHanSansCN-Regular", size: 14)).textInputAutocapitalization(.never).autocorrectionDisabled().padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
                        if candidates.isEmpty { Text("候选栏：输入拼音后显示候选与常用短语").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted) }
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 8) {
                                ForEach(Array(candidates.enumerated()), id: \.offset) { i, c in
                                    Button(c) { committed += c; composed = "" }.font(.custom("SourceHanSansCN-Bold", size: i == 0 ? 16 : 14)).foregroundStyle(i == 0 ? accent : text).padding(.horizontal, 12).padding(.vertical, 8).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                                }
                            }
                        }
                        Text(committed.isEmpty ? "已上屏内容会显示在这里…" : committed).font(.custom("SourceHanSansCN-Regular", size: 14.5)).foregroundStyle(committed.isEmpty ? muted : text).frame(maxWidth: .infinity, alignment: .leading).padding(12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    }
                    card {
                        Text("输入法设置").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
                        toggle("云拼音", $cloud); toggle("智能预测", $prediction); toggle("表情推荐", $emoji); toggle("模糊音（zh/z、ch/c、sh/s 等）", $fuzzy)
                        HStack { Text("每页候选数：\(pageSize)").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted); Spacer(); Stepper("", value: $pageSize, in: 3...9).labelsHidden() }
                    }
                    card {
                        Text("常用短语").font(.custom("SourceHanSansCN-Bold", size: 18)).foregroundStyle(text)
                        Text("候选栏优先展示，跨会话保存在本机。").font(.custom("SourceHanSansCN-Regular", size: 12.5)).foregroundStyle(muted)
                        HStack(spacing: 8) {
                            TextField("例如：收到，马上处理", text: $newPhrase).font(.custom("SourceHanSansCN-Regular", size: 13.5)).padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14))
                            Button("添加") { let v = newPhrase.trimmingCharacters(in: .whitespacesAndNewlines); if !v.isEmpty { setPhrases(phrases + [v]); newPhrase = "" } }.font(.custom("SourceHanSansCN-Bold", size: 13.5)).foregroundStyle(.white).padding(.horizontal, 14).padding(.vertical, 11).background(accent).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        ForEach(Array(phrases.enumerated()), id: \.offset) { i, p in
                            HStack { Text("• " + p).font(.custom("SourceHanSansCN-Regular", size: 13.5)).foregroundStyle(text); Spacer(); Button("删除") { var a = phrases; a.remove(at: i); setPhrases(a) }.font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(.red) }.padding(10).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                    }
                    card {
                        Text("搜狗风格输入法 1.0.0 · iOS 原生版").font(.custom("SourceHanSansCN-Bold", size: 16)).foregroundStyle(text)
                        Text("SwiftUI 原生界面，无 WebView；思源黑体随包内置。").font(.custom("SourceHanSansCN-Regular", size: 13)).foregroundStyle(muted)
                        Button { exit(0) } label: { Text("退出软件").font(.custom("SourceHanSansCN-Bold", size: 15)).foregroundStyle(text).frame(maxWidth: .infinity).padding(.vertical, 12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous)) }
                    }
                }.padding(16)
            }
        }.background(bg.ignoresSafeArea())
    }

    @ViewBuilder private func card<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 10, content: content).padding(16).frame(maxWidth: .infinity, alignment: .leading).background(cardBg).clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous)).overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(border, lineWidth: 1))
    }
    private func toggle(_ label: String, _ v: Binding<Bool>) -> some View {
        Button { v.wrappedValue.toggle() } label: {
            HStack { Text(label).font(.custom("SourceHanSansCN-Regular", size: 14)).foregroundStyle(text); Spacer(); Text(v.wrappedValue ? "已开启" : "已关闭").font(.custom("SourceHanSansCN-Bold", size: 12.5)).foregroundStyle(v.wrappedValue ? accent : muted) }.padding(12).background(fieldBg).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
    }
}
