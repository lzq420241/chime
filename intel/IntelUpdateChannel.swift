import Foundation
import CryptoKit

/// This key authenticates the complete release manifest, including the ZIP hash and channel.
/// Ad-hoc codesigning alone does not authenticate a fork's publisher.
struct IntelSignedUpdate: Codable, Sendable {
    let channel: String
    let architecture: String
    let minimum_macos: String
    let release_tag: String
    let build_revision: Int
    let version: String
    let app_zip_url: String
    let app_zip_sha256: String
    let app_zip_bytes: UInt64
    let base_model_version: String

    var appManifest: ChimeReleaseManifest {
        // Keep the existing preferences UI, without enabling upstream model/pack updates.
        let data = try! JSONSerialization.data(withJSONObject: [
            "version": version, "pkg_sha256": "", "zip_sha256": app_zip_sha256,
            "classics_sha256": "", "tech_sha256": "",
            "app_zip_url": app_zip_url, "app_zip_sha256": app_zip_sha256,
            "app_zip_bytes": app_zip_bytes
        ])
        return try! JSONDecoder().decode(ChimeReleaseManifest.self, from: data)
    }

    func isNewer(than version: String, revision: Int) -> Bool {
        if self.version == version { return build_revision > revision }
        return self.version.compare(version, options: .numeric) == .orderedDescending
    }
}

enum IntelUpdateChannel {
    static let repository = "lzq420241/chime"
    static let publicKeyBase64 = "poFTK/ocRoSsqSb5LoBYba0pFXR8pmanFKKCq1yS4M4="
    static let channel = "lzq420241/chime:intel-cpu"

    enum VerificationError: Error { case invalidRelease, invalidSignature, invalidManifest }

    struct Release: Decodable {
        let tag_name: String
        let draft: Bool
        let prerelease: Bool
        let assets: [Asset]
    }
    struct Asset: Decodable {
        let name: String
        let browser_download_url: String
    }

    static func isReleaseTag(_ tag: String) -> Bool {
        tag.range(of: #"^intel-v[0-9]+\.[0-9]+\.[0-9]+-r[1-9][0-9]*$"#,
                  options: .regularExpression) != nil
    }

    static func allowedURL(_ value: String, tag: String, name: String) -> Bool {
        guard let url = URL(string: value) else { return false }
        return url.scheme == "https" && url.host == "github.com" && url.port == nil
            && url.user == nil && url.password == nil && url.query == nil && url.fragment == nil
            && url.path == "/\(repository)/releases/download/\(tag)/\(name)"
    }

    static func verify(data: Data, signature: Data, tag: String) throws -> IntelSignedUpdate {
        guard isReleaseTag(tag),
              let keyBytes = Data(base64Encoded: publicKeyBase64),
              let key = try? Curve25519.Signing.PublicKey(rawRepresentation: keyBytes),
              key.isValidSignature(signature, for: data)
        else { throw VerificationError.invalidSignature }
        let update = try JSONDecoder().decode(IntelSignedUpdate.self, from: data)
        guard update.channel == channel, update.architecture == "x86_64",
              update.base_model_version == "0.17.1", update.release_tag == tag,
              tag == "intel-v\(update.version)-r\(update.build_revision)",
              update.version.range(of: #"^[0-9]+\.[0-9]+\.[0-9]+$"#, options: .regularExpression) != nil,
              update.minimum_macos == "15.0", update.app_zip_bytes > 0,
              update.app_zip_sha256.range(of: #"^[a-f0-9]{64}$"#, options: .regularExpression) != nil,
              allowedURL(update.app_zip_url, tag: tag, name: "Chime-\(tag)-macos-x86_64.zip"),
              ProcessInfo.processInfo.isOperatingSystemAtLeast(
                OperatingSystemVersion(majorVersion: 15, minorVersion: 0, patchVersion: 0))
        else { throw VerificationError.invalidManifest }
        return update
    }

    static func fetch(session: URLSession) async throws -> IntelSignedUpdate {
        func get(_ url: URL) async throws -> Data {
            let (data, response) = try await session.data(from: url)
            guard let http = response as? HTTPURLResponse, http.statusCode == 200,
                  data.count <= 8_000_000 else { throw VerificationError.invalidRelease }
            return data
        }
        let api = URL(string: "https://api.github.com/repos/\(repository)/releases?per_page=100")!
        let releases = try JSONDecoder().decode([Release].self, from: await get(api))
        let eligible = releases.filter { !$0.draft && !$0.prerelease && isReleaseTag($0.tag_name) }
            .sorted { $0.tag_name.compare($1.tag_name, options: .numeric) == .orderedDescending }
        guard let release = eligible.first else { throw VerificationError.invalidRelease }
        func asset(_ name: String) throws -> URL {
            guard let value = release.assets.first(where: { $0.name == name })?.browser_download_url,
                  allowedURL(value, tag: release.tag_name, name: name), let url = URL(string: value)
            else { throw VerificationError.invalidRelease }
            return url
        }
        let data = try await get(asset("intel-update.json"))
        let signature = try await get(asset("intel-update.sig"))
        return try verify(data: data, signature: signature, tag: release.tag_name)
    }

    static func verifyApp(at url: URL, update: IntelSignedUpdate) -> Bool {
        guard let bundle = Bundle(url: url), bundle.bundleIdentifier == "app.tyrchen.inputmethod.Chime",
              bundle.infoDictionary?["CFBundleShortVersionString"] as? String == update.version,
              bundle.infoDictionary?["ChimeIntelRevision"] as? Int == update.build_revision,
              bundle.infoDictionary?["ChimeUpdateChannel"] as? String == channel
        else { return false }
        func output(_ executable: String, _ args: [String]) -> (Int32, String) {
            let process = Process()
            let pipe = Pipe()
            process.executableURL = URL(fileURLWithPath: executable)
            process.arguments = args
            process.standardOutput = pipe
            process.standardError = FileHandle.nullDevice
            do {
                try process.run()
                let data = pipe.fileHandleForReading.readDataToEndOfFile()
                process.waitUntilExit()
                return (process.terminationStatus, String(decoding: data, as: UTF8.self))
            } catch { return (-1, "") }
        }
        let binary = url.appendingPathComponent("Contents/MacOS/Chime").path
        let arch = output("/usr/bin/lipo", ["-archs", binary])
        guard arch.0 == 0, arch.1.trimmingCharacters(in: .whitespacesAndNewlines) == "x86_64" else { return false }
        return output("/usr/bin/codesign", ["--verify", "--deep", "--strict", url.path]).0 == 0
    }
}
