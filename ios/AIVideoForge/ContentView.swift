import SwiftUI

struct AITask: Identifiable { let id = UUID(); let prompt: String; let model: String; let status: String }
struct ContentView: View {
    @State private var tab = 0
    @State private var platform = 0
    @State private var model = 0
    @State private var mode = 0
    @State private var prompt = ""
    @State private var tasks: [AITask] = []
    @State private var apiKey = ""
    private let purple = Color(red: 0.357, green: 0.298, blue: 0.961)
    private let platforms = ["火山方舟 / 豆包官方","极客智坊","APIZZZ","快手可灵"]
    private let models = ["doubao-seedance-2-0-260128","seedance-1.0-pro","kling-v2-master","sora-2"]
    private let modes = ["文生视频","图生视频","首尾帧","多图生成","多模态参考"]
    private var bg: Color { Color(red: 0.933, green: 0.949, blue: 1.0) }
    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    HStack { Text("AI").font(.system(size: 15, weight: .bold)).foregroundColor(.white).padding(8).background(Color(red: 0.078, green: 0.722, blue: 0.651)).clipShape(RoundedRectangle(cornerRadius: 10)); Text("AIVideoForge").font(.system(size: 22, weight: .bold)).foregroundColor(.primary); Spacer() }
                    Text("v1.3.1 · iOS 原生版 · 多平台 AI 视频生成工作台").font(.system(size: 12)).foregroundColor(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(["视频生成","任务管理","系统配置"], id: \.self) { t in let i = ["视频生成","任务管理","系统配置"].firstIndex(of: t) ?? 0; Button(t) { tab = i }.font(.system(size: 13, weight: .semibold)).foregroundColor(tab == i ? .white : purple).padding(.horizontal, 14).padding(.vertical, 8).background(tab == i ? purple : Color.white).clipShape(Capsule()) } } }
                    if tab == 0 {
                        card("视频生成", "按模式选择模型、填写 Prompt 与参数（iOS 精简端为本地任务演示，不发起真实 API 请求）。")
                        VStack(alignment: .leading, spacing: 8) { Text("平台与模型").font(.system(size: 15, weight: .bold)); Picker("平台", selection: $platform) { ForEach(0..<platforms.count, id: \.self) { Text(platforms[$0]) } }.pickerStyle(.menu); Picker("模型", selection: $model) { ForEach(0..<models.count, id: \.self) { Text(models[$0]) } }.pickerStyle(.menu); ScrollView(.horizontal, showsIndicators: false) { HStack { ForEach(0..<modes.count, id: \.self) { i in Button(modes[i]) { mode = i }.font(.system(size: 12, weight: .semibold)).foregroundColor(mode == i ? .white : purple).padding(.horizontal, 10).padding(.vertical, 6).background(mode == i ? purple : purple.opacity(0.12)).clipShape(Capsule()) } } } }.padding(14).background(Color.white).clipShape(RoundedRectangle(cornerRadius: 18))
                        VStack(alignment: .leading, spacing: 8) { Text("Prompt（多个 Prompt 之间空一行）").font(.system(size: 15, weight: .bold)); TextEditor(text: $prompt).frame(height: 110).overlay(RoundedRectangle(cornerRadius: 10).stroke(Color.gray.opacity(0.3))); Button("开始生成") { let list = prompt.components(separatedBy: "\n\n").map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }; for p in list { tasks.insert(AITask(prompt: p, model: models[model], status: "排队中（本地演示）"), at: 0) }; if !list.isEmpty { prompt = ""; tab = 1 } }.font(.system(size: 14, weight: .semibold)).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 10).background(purple).clipShape(RoundedRectangle(cornerRadius: 12)) }.padding(14).background(Color.white).clipShape(RoundedRectangle(cornerRadius: 18))
                        card("请求体参数 JSON 预览", "{\n  \"model\": \"\(models[model])\",\n  \"mode\": \"\(modes[mode])\",\n  \"duration\": 6,\n  \"resolution\": \"720p\"\n}")
                    } else if tab == 1 {
                        card("任务管理", tasks.isEmpty ? "暂无任务。在视频生成页创建任务后显示于此。" : "共 \(tasks.count) 个本地任务")
                        ForEach(tasks) { t in card("任务 · \(t.status)", "模型：\(t.model)\nPrompt：\(t.prompt)") }
                    } else {
                        VStack(alignment: .leading, spacing: 8) { Text("平台与 API Key").font(.system(size: 15, weight: .bold)); TextField("API Key（仅本地演示保存）", text: $apiKey).textFieldStyle(.roundedBorder); Text("支持 4 个平台模板；iOS 精简端不发起网络请求，仅保存输入。").font(.system(size: 12)).foregroundColor(.secondary) }.padding(14).background(Color.white).clipShape(RoundedRectangle(cornerRadius: 18))
                        card("关于", "AIVideoForge 原生版 1.3.1 · iOS SwiftUI 源码（iOS 16+，bundle id com.aivideo.forge）。\n\n纯 SwiftUI 无 WebView；本地任务/配置演示，不含真实 API 调用/轮询/下载。Linux 无 Xcode 未编译、未真机测试。软件默认中文。")
                    }
                }.padding(16)
            }
        }
    }
    private func card(_ t: String, _ b: String) -> some View { VStack(alignment: .leading, spacing: 6) { Text(t).font(.system(size: 15, weight: .bold)); Text(b).font(.system(size: 13)).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true) }.padding(14).frame(maxWidth: .infinity, alignment: .leading).background(Color.white).clipShape(RoundedRectangle(cornerRadius: 18)) }
}
