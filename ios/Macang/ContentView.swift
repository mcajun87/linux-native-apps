import SwiftUI

private let accent = Color(red: 0.408, green: 0.282, blue: 0.847)
private let bg = Color(red: 0.961, green: 0.961, blue: 0.976)
private let muted = Color(red: 0.435, green: 0.435, blue: 0.478)
private let stroke = Color(red: 0.898, green: 0.898, blue: 0.925)

extension View {
    func appFont(_ size: CGFloat = 15, bold: Bool = false) -> some View {
        self.font(.custom(bold ? "SourceHanSansCN-Bold" : "SourceHanSansCN-Regular", size: size))
    }
}
struct CardModifier: ViewModifier {
    func body(content: Content) -> some View {
        content.padding(16).frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.white).clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous).stroke(stroke, lineWidth: 1))
    }
}
extension View { func card() -> some View { modifier(CardModifier()) } }
struct Chip: View {
    let text: String; let selected: Bool; let action: () -> Void
    var body: some View {
        Button(action: action) {
            Text(text).appFont(13, bold: true).foregroundColor(selected ? accent : muted)
                .padding(.horizontal, 14).padding(.vertical, 8)
                .background(selected ? Color(red: 0.925, green: 0.898, blue: 1) : Color.white)
                .clipShape(Capsule()).overlay(Capsule().stroke(selected ? Color.clear : stroke, lineWidth: 1))
        }
    }
}

struct ContentView: View {
    @StateObject var client = GHClient.shared
    @State var tab = 0
    var body: some View {
        TabView(selection: $tab) {
            ReposView().tabItem { Label("仓库", systemImage: "folder") }.tag(0)
            SearchView().tabItem { Label("搜索", systemImage: "magnifyingglass") }.tag(1)
            MeView().tabItem { Label("我的", systemImage: "person") }.tag(2)
        }.tint(accent).background(bg)
    }
}

struct LoginView: View {
    @StateObject var client = GHClient.shared
    @State var token = ""
    @State var busy = false
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("码仓 Macang").appFont(30, bold: true).foregroundColor(.black)
                Text("原生 GitHub 客户端 · iPhone iOS 版").appFont(14).foregroundColor(muted)
                VStack(alignment: .leading, spacing: 12) {
                    Text("GitHub 个人访问令牌（classic，勾选 repo 与 read:user）").appFont(13, bold: true).foregroundColor(muted)
                    SecureField("ghp_… 或 github_pat_…", text: $token).textInputAutocapitalization(.never).autocorrectionDisabled()
                        .appFont(14).padding(12).background(Color(red: 0.961, green: 0.961, blue: 0.976)).clipShape(RoundedRectangle(cornerRadius: 14))
                    Button {
                        client.token = token.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard client.loggedIn else { return }
                        busy = true
                        Task { await client.loadMe(); busy = false }
                    } label: {
                        Text(busy ? "连接中…" : "登录").appFont(16, bold: true).foregroundColor(.white).frame(maxWidth: .infinity).padding(.vertical, 14).background(accent).clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }
                    if let e = client.error { Text(e).appFont(13).foregroundColor(.red) }
                }.card()
                Text("令牌只保存在本机 UserDefaults，不随任何上传离开设备；不包含任何系统电源动作。").appFont(12.5).foregroundColor(muted)
            }.padding(18)
        }.background(bg.ignoresSafeArea())
    }
}

struct ReposView: View {
    @StateObject var client = GHClient.shared
    @State var repos: [GHRepo] = []
    @State var filter = "全部"
    @State var loading = false
    @State var error: String?
    let filters = ["全部", "公开", "私有", "已归档"]
    var shown: [GHRepo] {
        repos.filter { r in
            switch filter {
            case "公开": return !(r.private ?? false)
            case "私有": return r.private ?? false
            case "已归档": return r.archived ?? false
            default: return true
            }
        }
    }
    var body: some View {
        NavigationView {
            ZStack {
                bg.ignoresSafeArea()
                if !client.loggedIn { LoginView() }
                else {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 12) {
                            HStack { Text("@\(client.user?.login ?? "已登录") · \(shown.count) 个仓库").appFont(15, bold: true); Spacer(); Button { Task { await load() } } label: { Image(systemName: "arrow.clockwise").foregroundColor(accent) } }
                            ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(filters, id: \.self) { f in Chip(text: f, selected: filter == f) { filter = f } } } }
                            if loading { ProgressView().frame(maxWidth: .infinity).padding(.top, 30) }
                            if let e = error { Text(e).appFont(13).foregroundColor(.red).card() }
                            ForEach(shown) { r in NavigationLink(destination: RepoDetailView(full: r.full_name)) { RepoRow(repo: r) }.buttonStyle(.plain) }
                            if shown.isEmpty && !loading { Text("没有符合条件的仓库").appFont(14).foregroundColor(muted).card() }
                        }.padding(16)
                    }
                }
            }.navigationTitle("仓库").navigationBarTitleDisplayMode(.inline)
            .task { if client.loggedIn { await load(); if client.user == nil { await client.loadMe() } } }
        }.navigationViewStyle(.stack)
    }
    func load() async {
        loading = true; error = nil
        do { repos = try await client.repos() } catch { self.error = error.localizedDescription }
        loading = false
    }
}

struct RepoRow: View {
    let repo: GHRepo
    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Text(String(repo.name.prefix(1)).uppercased()).appFont(18, bold: true).foregroundColor(.white).frame(width: 42, height: 42).background(accent).clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Text(repo.name).appFont(16, bold: true).foregroundColor(.black).lineLimit(1)
                    if repo.private ?? false { Text("私有").appFont(10, bold: true).foregroundColor(accent).padding(.horizontal, 6).padding(.vertical, 2).background(Color(red: 0.925, green: 0.898, blue: 1)).clipShape(Capsule()) }
                    if repo.archived ?? false { Text("已归档").appFont(10, bold: true).foregroundColor(muted).padding(.horizontal, 6).padding(.vertical, 2).background(Color(red: 0.95, green: 0.95, blue: 0.96)).clipShape(Capsule()) }
                }
                if let d = repo.description, !d.isEmpty { Text(d).appFont(13).foregroundColor(muted).lineLimit(2) }
                HStack(spacing: 10) {
                    if let l = repo.language { Text(l).appFont(12).foregroundColor(muted) }
                    Text("★ \(repo.stargazers_count ?? 0)").appFont(12).foregroundColor(muted)
                    Spacer()
                }
            }
        }.card()
    }
}

struct RepoDetailView: View {
    let full: String
    @StateObject var client = GHClient.shared
    @State var repo: GHRepo?
    @State var tab = 0
    @State var contents: [GHContent] = []
    @State var readme = ""
    @State var commits: [GHCommitItem] = []
    @State var issues: [GHIssue] = []
    @State var releases: [GHRelease] = []
    @State var error: String?
    @State var loading = false
    var body: some View {
        ZStack {
            bg.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    if let r = repo {
                        VStack(alignment: .leading, spacing: 8) {
                            HStack { Text(r.full_name).appFont(20, bold: true).lineLimit(2); Spacer(); Text(r.private ?? false ? "私有" : "公开").appFont(11, bold: true).foregroundColor(accent).padding(.horizontal, 8).padding(.vertical, 4).background(Color(red: 0.925, green: 0.898, blue: 1)).clipShape(Capsule()) }
                            if let d = r.description { Text(d).appFont(13.5).foregroundColor(muted) }
                            HStack(spacing: 12) {
                                Text("★ \(r.stargazers_count ?? 0)").appFont(12.5)
                                Text("复刻 \(r.forks_count ?? 0)").appFont(12.5)
                                if let l = r.language { Text(l).appFont(12.5) }
                            }.foregroundColor(muted)
                        }.card()
                    }
                    ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 8) { ForEach(["代码", "提交", "问题", "发布"], id: \.self) { i in let idx = ["代码", "提交", "问题", "发布"].firstIndex(of: i) ?? 0; Chip(text: i, selected: tab == idx) { tab = idx } } } }
                    if loading { ProgressView().frame(maxWidth: .infinity).padding(.top, 20) }
                    if let e = error { Text(e).appFont(13).foregroundColor(.red).card() }
                    if tab == 0 { codeView } else if tab == 1 { commitView } else if tab == 2 { issueView } else { releaseView }
                }.padding(16)
            }
        }.navigationTitle(full).navigationBarTitleDisplayMode(.inline)
        .task { await load() }
    }
    var codeView: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(contents) { c in
                HStack(spacing: 10) {
                    Image(systemName: c.type == "dir" ? "folder.fill" : "doc.text").foregroundColor(accent)
                    Text(c.name ?? c.path ?? "").appFont(14, bold: c.type == "dir")
                    Spacer()
                    if let s = c.size, c.type != "dir" { Text("\(s) B").appFont(11).foregroundColor(muted) }
                }.card()
            }
            if !readme.isEmpty {
                VStack(alignment: .leading, spacing: 6) { Text("README").appFont(13, bold: true).foregroundColor(accent); Text(readme).appFont(13).foregroundColor(.black) }.card()
            }
        }
    }
    var commitView: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(commits) { c in
                VStack(alignment: .leading, spacing: 4) {
                    Text((c.commit?.message ?? "").components(separatedBy: "\n").first ?? "").appFont(14, bold: true).lineLimit(2)
                    Text("\(c.commit?.author?.name ?? "") · \(c.commit?.author?.date ?? "") · \(c.sha.prefix(7))").appFont(11.5).foregroundColor(muted)
                }.card()
            }
        }
    }
    var issueView: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(issues) { it in
                VStack(alignment: .leading, spacing: 4) {
                    Text((it.pull_request == nil ? "Issue" : "PR") + " #\(it.number) · \(it.state ?? "")").appFont(11.5, bold: true).foregroundColor(it.state == "open" ? .green : muted)
                    Text(it.title).appFont(14, bold: true)
                    Text("by \(it.user?.login ?? "") · \(it.comments ?? 0) 条评论").appFont(11.5).foregroundColor(muted)
                }.card()
            }
        }
    }
    var releaseView: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(releases) { r in
                VStack(alignment: .leading, spacing: 4) {
                    HStack { Text(r.name ?? r.tag_name).appFont(15, bold: true); if r.prerelease ?? false { Text("预发布").appFont(10, bold: true).foregroundColor(accent) } }
                    if let b = r.body, !b.isEmpty { Text(b).appFont(12.5).foregroundColor(muted).lineLimit(6) }
                    ForEach(r.assets ?? []) { a in Text("附件：\(a.name)  \((a.size ?? 0) / 1024) KB").appFont(11.5).foregroundColor(muted) }
                }.card()
            }
        }
    }
    func load() async {
        loading = true; error = nil
        do {
            repo = try await client.repo(full)
            contents = (try? await client.contents(full)) ?? []
            if let rd = try? await client.readme(full), let b64 = rd.content {
                let clean = b64.replacingOccurrences(of: "\n", with: "")
                readme = Data(base64Encoded: clean).flatMap { String(data: $0, encoding: .utf8) } ?? ""
            }
            commits = (try? await client.commits(full)) ?? []
            issues = (try? await client.issues(full)) ?? []
            releases = (try? await client.releases(full)) ?? []
        } catch { self.error = error.localizedDescription }
        loading = false
    }
}

struct SearchView: View {
    @StateObject var client = GHClient.shared
    @State var query = ""
    @State var mode = "仓库"
    @State var repos: [GHRepo] = []
    @State var users: [GHUser] = []
    @State var error: String?
    @State var loading = false
    var body: some View {
        NavigationView {
            ZStack {
                bg.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack(spacing: 8) {
                            TextField("搜索仓库或用户…", text: $query).appFont(14).padding(12).background(Color.white).clipShape(RoundedRectangle(cornerRadius: 16)).overlay(RoundedRectangle(cornerRadius: 16).stroke(stroke))
                            Button("搜索") { Task { await run() } }.appFont(14, bold: true).foregroundColor(.white).padding(.horizontal, 16).padding(.vertical, 12).background(accent).clipShape(RoundedRectangle(cornerRadius: 16))
                        }
                        HStack(spacing: 8) { ForEach(["仓库", "用户"], id: \.self) { m in Chip(text: m, selected: mode == m) { mode = m } } }
                        if loading { ProgressView().frame(maxWidth: .infinity) }
                        if let e = error { Text(e).appFont(13).foregroundColor(.red).card() }
                        if mode == "仓库" { ForEach(repos) { r in NavigationLink(destination: RepoDetailView(full: r.full_name)) { RepoRow(repo: r) }.buttonStyle(.plain) } }
                        else { ForEach(users) { u in HStack(spacing: 12) { Text(String(u.login.prefix(1)).uppercased()).appFont(18, bold: true).foregroundColor(.white).frame(width: 42, height: 42).background(accent).clipShape(Circle()); VStack(alignment: .leading) { Text(u.login).appFont(15, bold: true); if let n = u.name { Text(n).appFont(12).foregroundColor(muted) } } }.card() } }
                    }.padding(16)
                }
            }.navigationTitle("搜索").navigationBarTitleDisplayMode(.inline)
        }.navigationViewStyle(.stack)
    }
    func run() async {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines); guard !q.isEmpty else { return }
        loading = true; error = nil
        do {
            if mode == "仓库" { repos = try await client.searchRepos(q); users = [] }
            else { users = try await client.searchUsers(q); repos = [] }
        } catch { self.error = error.localizedDescription }
        loading = false
    }
}

struct MeView: View {
    @StateObject var client = GHClient.shared
    @State var showSettings = false
    var body: some View {
        NavigationView {
            ZStack {
                bg.ignoresSafeArea()
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 12) {
                                Text(String((client.user?.login ?? "M").prefix(1)).uppercased()).appFont(22, bold: true).foregroundColor(.white).frame(width: 54, height: 54).background(accent).clipShape(Circle())
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(client.user?.name?.isEmpty == false ? client.user!.name! : (client.user?.login ?? "未登录")).appFont(18, bold: true)
                                    Text("@\(client.user?.login ?? "未连接")").appFont(12.5).foregroundColor(muted)
                                }
                                Spacer()
                                Text(client.loggedIn ? "已登录" : "未登录").appFont(11, bold: true).foregroundColor(client.loggedIn ? .green : muted).padding(.horizontal, 8).padding(.vertical, 5).background(Color(red: 0.92, green: 0.97, blue: 0.93)).clipShape(Capsule())
                            }
                            if let b = client.user?.bio { Text(b).appFont(13).foregroundColor(muted) }
                            HStack(spacing: 14) {
                                Text("仓库 \(client.user?.public_repos ?? 0)").appFont(12.5).foregroundColor(muted)
                                Text("关注者 \(client.user?.followers ?? 0)").appFont(12.5).foregroundColor(muted)
                                Text("关注 \(client.user?.following ?? 0)").appFont(12.5).foregroundColor(muted)
                            }
                            if client.loggedIn { Button("退出登录") { client.token = ""; client.user = nil }.appFont(14, bold: true).foregroundColor(.red).padding(.horizontal, 14).padding(.vertical, 9).background(Color.white).clipShape(Capsule()).overlay(Capsule().stroke(stroke)) }
                        }.card()
                        Button { showSettings = true } label: {
                            HStack { VStack(alignment: .leading, spacing: 3) { Text("接口与关于").appFont(15, bold: true).foregroundColor(.black); Text("API 地址、外观、版本与开源字体").appFont(12.5).foregroundColor(muted) }; Spacer(); Image(systemName: "chevron.right").foregroundColor(muted) }.card()
                        }.buttonStyle(.plain)
                        VStack(alignment: .leading, spacing: 4) { Text("码仓 Macang iOS 1.0.0").appFont(15, bold: true); Text("原生 SwiftUI 客户端 · 澎湃 4 / One UI 9.5 风格 · 思源黑体 Source Han Sans 随包内置并应用。").appFont(12.5).foregroundColor(muted) }.card()
                    }.padding(16)
                }
            }.navigationTitle("我的").navigationBarTitleDisplayMode(.inline)
            .sheet(isPresented: $showSettings) { SettingsView() }
            .task { if client.loggedIn && client.user == nil { await client.loadMe() } }
        }.navigationViewStyle(.stack)
    }
}

struct SettingsView: View {
    @StateObject var client = GHClient.shared
    @Environment(\.dismiss) var dismiss
    var body: some View {
        NavigationView {
            Form {
                Section("接口") { TextField("API 地址", text: $client.apiBase).textInputAutocapitalization(.never).autocorrectionDisabled() }
                Section("外观") { Text("跟随系统浅色 / 深色主题；卡片大圆角 24pt、Tonal 胶囊筛选。") }
                Section("关于") { Text("码仓 Macang 1.0.0\n纯 SwiftUI 原生，无 WebView。") }
            }.navigationTitle("设置").toolbar { ToolbarItem(placement: .confirmationAction) { Button("完成") { dismiss() } } }
        }
    }
}
