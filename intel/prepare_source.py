#!/usr/bin/env python3
"""Apply the CPU port strictly: changed upstream context must fail the build."""
from pathlib import Path
import shutil
import subprocess
import sys

here = Path(__file__).resolve().parent
source = Path(sys.argv[1]).resolve()
subprocess.run(['git', 'apply', '--check', str(here / 'compat.patch')], cwd=source, check=True)
subprocess.run(['git', 'apply', str(here / 'compat.patch')], cwd=source, check=True)
subprocess.run(['git', 'apply', '--check', str(here / 'candidate-progress.patch')], cwd=source, check=True)
subprocess.run(['git', 'apply', str(here / 'candidate-progress.patch')], cwd=source, check=True)
cargo = source / 'Cargo.toml'
assert '[patch.crates-io]' not in cargo.read_text(), 'Review upstream dependency patches first'
cargo.write_text(cargo.read_text() + '\n[patch.crates-io]\nmlx-sys = { path = "../vendor/mlx-sys" }\n')
shutil.copytree(here / 'vendor/mlx-sys', source.parent / 'vendor/mlx-sys', dirs_exist_ok=True)
for name, target in [('half_test.rs', 'crates/neural/tests/intel_half.rs'),
                     ('model_probe.rs', 'crates/neural/examples/intel_probe.rs'),
                     ('engine_probe.rs', 'crates/core/examples/intel_engine_probe.rs'),
                     ('progress_probe.rs', 'crates/core/examples/intel_progress_probe.rs'),
                     ('candidate_progress.rs', 'crates/neural/src/candidate_progress.rs'),
                     ('timing_tests.rs', 'crates/core/src/intel_timing_tests.rs'),
                     ('worker_tests.rs', 'crates/neural/src/intel_worker_tests.rs'),
                     ('IntelAsyncTiming.swift', 'macos/Sources/ChimeIME/IntelAsyncTiming.swift'),
                     ('IntelUpdateChannel.swift', 'macos/Sources/ChimeIME/IntelUpdateChannel.swift')]:
    (source / target).parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(here / name, source / target)

path = source / 'macos/Sources/ChimeIME/UpdateManager.swift'
text = path.read_text()
text = text.replace('    private var periodicTimer: Timer?',
                    '    private var intelUpdate: IntelSignedUpdate?\n    private var periodicTimer: Timer?')
def wrap_method(signature, intel_body):
    global text
    start = text.index(signature) + len(signature)
    end = text.index('\n    }', start)
    original = text[start:end]
    text = text[:start] + '\n        #if arch(x86_64)\n' + intel_body + '\n        #else' + original + '\n        #endif' + text[end:]

wrap_method('public func refreshManifest(userInitiated: Bool) async {', '''        guard !isChecking else { return }
        isChecking = true
        defer { isChecking = false }
        do {
            let update = try await IntelUpdateChannel.fetch(session: Self.makeZeroTelemetrySession())
            let manifest = update.appManifest
            intelUpdate = update
            latestManifest = manifest
            availableBaseModelUpdate = nil
            let revision = Bundle.main.infoDictionary?["ChimeIntelRevision"] as? Int ?? 0
            UserDefaults.standard.set(Date().timeIntervalSince1970, forKey: Self.lastAutoCheckDefaultsKey)
            if update.isNewer(than: currentVersion, revision: revision) {
                availableAppUpdate = manifest
                statusMessage = "发现 Intel 更新 \\(update.release_tag)，来自 lzq420241/chime，更新签名已验证。"
                if !userInitiated { maybePromptBackgroundUpdateOnce(manifest: manifest) }
            } else {
                availableAppUpdate = nil
                if userInitiated { statusMessage = "当前已是最新 Intel 版本（v\\(currentVersion)-r\\(revision)）。" }
            }
        } catch {
            intelUpdate = nil
            availableAppUpdate = nil
            statusMessage = "Intel 更新检查失败：\\(error.localizedDescription)"
        }''')
wrap_method('public func installAvailableAppUpdate() {', '''        guard let manifest = availableAppUpdate, let update = intelUpdate,
              manifest.app_zip_sha256 == update.app_zip_sha256, !isUpdatingApp else { return }
        let bundleURL = Bundle.main.bundleURL
        guard FileManager.default.isWritableFile(atPath: bundleURL.deletingLastPathComponent().path) else {
            statusMessage = "Intel 版仅支持用户目录更新，请安装到 ~/Library/Input Methods。"
            return
        }
        isUpdatingApp = true
        Task { @MainActor in
            defer { isUpdatingApp = false }
            await performUserSpaceZipUpdate(manifest: manifest, targetBundleURL: bundleURL)
        }''')

start = text.index('        if useLiteAppZip,')
end = text.index('\n\n        guard let url', start)
original = text[start:end]
text = text[:start] + '''        #if arch(x86_64)
        guard let update = intelUpdate, manifest.version == update.version,
              manifest.app_zip_sha256 == update.app_zip_sha256,
              IntelUpdateChannel.allowedURL(update.app_zip_url, tag: update.release_tag,
                name: "Chime-\\(update.release_tag)-macos-x86_64.zip") else {
            statusMessage = "Intel 更新元数据未通过验证，已中止。"
            return
        }
        downloadURLString = update.app_zip_url
        expectedZipSha = update.app_zip_sha256
        expectedZipBytes = update.app_zip_bytes
        labelPrefix = "正在下载 Intel \\(update.release_tag)"
        #else
''' + original + '\n        #endif' + text[end:]

needle = '            guard Self.verifyAppCodeSignature(appURL: newAppURL) else {'
assert text.count(needle) == 1
text = text.replace(needle, '''            #if arch(x86_64)
            let appVerified = IntelUpdateChannel.verifyApp(at: newAppURL, update: update)
            #else
            let appVerified = Self.verifyAppCodeSignature(appURL: newAppURL)
            #endif
            guard appVerified else {''')
text = text.replace('            try? FileManager.default.removeItem(at: backupURL)\n            try? FileManager.default.removeItem(at: workDir)',
                    '            // Retain the previous app for recovery after relaunch.\n            try? FileManager.default.removeItem(at: workDir)')
text = text.replace('        let lastPrompted = UserDefaults.standard.string(forKey: Self.lastPromptedVersionDefaultsKey)',
                    '        let promptVersion = manifest.version + "-r" + String(intelUpdate?.build_revision ?? 0)\n        let lastPrompted = UserDefaults.standard.string(forKey: Self.lastPromptedVersionDefaultsKey)')
text = text.replace('lastPrompted != manifest.version', 'lastPrompted != promptVersion')
text = text.replace('UserDefaults.standard.set(manifest.version, forKey: Self.lastPromptedVersionDefaultsKey)',
                    'UserDefaults.standard.set(promptVersion, forKey: Self.lastPromptedVersionDefaultsKey)')
needle = '        alert.informativeText = "当前版本为'
pos = text.index(needle); end = text.index('\n',pos)
text = text[:pos] + '''        #if arch(x86_64)
        alert.informativeText = "来自 lzq420241/chime 的 Intel 版本。安装前将验证 Ed25519 更新签名、SHA-256、x86_64 架构和应用完整性。是否升级？"
        #else
''' + text[pos:end] + '\n        #endif' + text[end:]
text = text.replace('下载完成，正在校验 SHA-256 与 Apple Developer ID 签名…', '下载完成，正在校验更新包完整性与代码签名…')
text = text.replace('安全拦截：Apple Developer ID 代码签名校验未通过。', '安全拦截：代码签名、版本或架构校验未通过。')
path.write_text(text)
settings = source / 'macos/Sources/ChimeIME/SettingsWindow.swift'
settings_text = settings.read_text()
old_title = '版本与自动更新（零遥测 · SHA-256 + Apple 公证校验）'
assert settings_text.count(old_title) == 1, 'Review upstream update preferences before release'
settings_text = settings_text.replace(old_title, 'Intel 版本与自动更新（lzq420241/chime · 签名校验）')
settings_text = settings_text.replace('每 24 小时仅只读拉取静态版本号，零设备指纹与按键上传',
                                      '每 24 小时检查 Intel Release，零设备指纹与按键上传')
settings.write_text(settings_text)
print('Applied Intel CPU port and signed fork update channel.')
