import Foundation

struct GHRepo: Codable, Identifiable, Hashable {
    let id: Int
    let full_name: String
    let name: String
    let owner: GHOwner?
    let description: String?
    let private: Bool?
    let fork: Bool?
    let stargazers_count: Int?
    let forks_count: Int?
    let language: String?
    let updated_at: String?
    let archived: Bool?
    let default_branch: String?
    let html_url: String?
}
struct GHOwner: Codable, Hashable {
    let login: String
    let avatar_url: String?
}
struct GHUser: Codable, Identifiable, Hashable {
    var id: Int { login.hashValue }
    let login: String
    let name: String?
    let avatar_url: String?
    let bio: String?
    let public_repos: Int?
    let followers: Int?
    let following: Int?
}
struct GHContent: Codable, Identifiable, Hashable {
    var id: String { path ?? name ?? UUID().uuidString }
    let name: String?
    let path: String?
    let type: String?
    let size: Int?
    let sha: String?
    let content: String?
    let encoding: String?
    let download_url: String?
}
struct GHCommitItem: Codable, Identifiable, Hashable {
    var id: String { sha }
    let sha: String
    let commit: GHCommitMeta?
    let author: GHOwner?
}
struct GHCommitMeta: Codable, Hashable {
    let message: String?
    let author: GHCommitAuthor?
}
struct GHCommitAuthor: Codable, Hashable {
    let name: String?
    let date: String?
}
struct GHIssue: Codable, Identifiable, Hashable {
    let id: Int
    let number: Int
    let title: String
    let body: String?
    let state: String?
    let html_url: String?
    let user: GHOwner?
    let comments: Int?
    let pull_request: GHPullRequestRef?
}
struct GHPullRequestRef: Codable, Hashable {
    let url: String?
}
struct GHRelease: Codable, Identifiable, Hashable {
    let id: Int
    let tag_name: String
    let name: String?
    let body: String?
    let prerelease: Bool?
    let published_at: String?
    let assets: [GHAsset]?
}
struct GHAsset: Codable, Identifiable, Hashable {
    let id: Int
    let name: String
    let size: Int?
    let download_count: Int?
    let browser_download_url: String?
}

final class GHClient: ObservableObject {
    static let shared = GHClient()
    @Published var token: String = UserDefaults.standard.string(forKey: "macang_token") ?? "" {
        didSet { UserDefaults.standard.set(token, forKey: "macang_token") }
    }
    @Published var apiBase: String = UserDefaults.standard.string(forKey: "macang_api") ?? "https://api.github.com" {
        didSet { UserDefaults.standard.set(apiBase, forKey: "macang_api") }
    }
    @Published var user: GHUser?
    @Published var error: String?

    var loggedIn: Bool { !token.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    func request<T: Decodable>(_ path: String, method: String = "GET", body: [String: Any]? = nil, as type: T.Type) async throws -> T {
        guard let url = URL(string: apiBase.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + path) else { throw NSError(domain: "Macang", code: -1, userInfo: [NSLocalizedDescriptionKey: "无效地址"]) }
        var req = URLRequest(url: url)
        req.httpMethod = method
        req.timeoutInterval = 25
        req.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        req.setValue("MacangIOS/1.0.0", forHTTPHeaderField: "User-Agent")
        if !token.isEmpty { req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if let body = body {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let (data, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse else { throw NSError(domain: "Macang", code: -2, userInfo: [NSLocalizedDescriptionKey: "无响应"]) }
        if !(200..<300).contains(http.statusCode) {
            let message = (try? JSONSerialization.jsonObject(with: data) as? [String: Any])?["message"] as? String
            throw NSError(domain: "Macang", code: http.statusCode, userInfo: [NSLocalizedDescriptionKey: message ?? "请求失败 HTTP \(http.statusCode)"])
        }
        return try JSONDecoder().decode(T.self, from: data)
    }

    func loadMe() async {
        do { let u: GHUser = try await request("/user", as: GHUser.self); await MainActor.run { self.user = u; self.error = nil } }
        catch { await MainActor.run { self.error = error.localizedDescription } }
    }
    func repos() async throws -> [GHRepo] { try await request("/user/repos?per_page=100&sort=updated", as: [GHRepo].self) }
    func repo(_ full: String) async throws -> GHRepo { try await request("/repos/\(full)", as: GHRepo.self) }
    func contents(_ full: String, path: String = "") async throws -> [GHContent] {
        let p = path.isEmpty ? "/repos/\(full)/contents" : "/repos/\(full)/contents/\(path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? path)"
        return try await request(p, as: [GHContent].self)
    }
    func readme(_ full: String) async throws -> GHContent { try await request("/repos/\(full)/readme", as: GHContent.self) }
    func commits(_ full: String) async throws -> [GHCommitItem] { try await request("/repos/\(full)/commits?per_page=30", as: [GHCommitItem].self) }
    func issues(_ full: String) async throws -> [GHIssue] { try await request("/repos/\(full)/issues?state=all&per_page=30", as: [GHIssue].self) }
    func releases(_ full: String) async throws -> [GHRelease] { try await request("/repos/\(full)/releases?per_page=20", as: [GHRelease].self) }
    func searchRepos(_ q: String) async throws -> [GHRepo] { let r: GHSearch<GHRepo> = try await request("/search/repositories?q=\(q.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? q)", as: GHSearch<GHRepo>.self); return r.items ?? [] }
    func searchUsers(_ q: String) async throws -> [GHUser] { let r: GHSearch<GHUser> = try await request("/search/users?q=\(q.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? q)", as: GHSearch<GHUser>.self); return r.items ?? [] }
}
struct GHSearch<T: Decodable>: Decodable { let items: [T]? }
