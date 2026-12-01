#!/usr/bin/env python3
"""Exercise the real Swift verifier with signed positive and negative fixtures."""
from pathlib import Path
import base64
import json
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
source = Path(sys.argv[1])
manifest = json.loads(Path(sys.argv[2]).read_text())
app = str(Path(sys.argv[3]).resolve())
with tempfile.TemporaryDirectory(prefix='chime-updater-test-') as tmp:
    tmp = Path(tmp)
    key = tmp / 'key.pem'
    subprocess.run(['openssl', 'genpkey', '-algorithm', 'ED25519', '-out', str(key)], check=True)
    der = subprocess.check_output(['openssl', 'pkey', '-in', str(key), '-pubout', '-outform', 'DER'])
    public = base64.b64encode(der[-32:]).decode()
    swift = (here / 'IntelUpdateChannel.swift').read_text().replace((here / 'update-public-key.txt').read_text().strip(), public)
    (tmp / 'IntelUpdateChannel.swift').write_text(swift)
    original = (source / 'macos/Sources/ChimeIME/UpdateManager.swift').read_text()
    struct = original[original.index('public struct ChimeReleaseManifest:'):original.index('/// Metadata for official')]
    (tmp / 'Manifest.swift').write_text('import Foundation\n' + struct)
    cases = [('valid', {}, True), ('arm', {'architecture':'arm64'}, False),
             ('upstream', {'app_zip_url':manifest['app_zip_url'].replace('lzq420241', 'tyrchen')}, False),
             ('channel', {'channel':'upstream'}, False), ('revision', {'build_revision':999999}, False),
             ('model', {'base_model_version':'999.0.0'}, False), ('tampered', {}, False)]
    for name, updates, _ in cases:
        data = tmp / (name + '.json')
        data.write_text(json.dumps(manifest | updates))
        subprocess.run(['openssl','pkeyutl','-sign','-inkey',str(key),'-rawin','-in',str(data),'-out',str(tmp/(name+'.sig'))],check=True)
        if name == 'tampered':
            data.write_bytes(data.read_bytes() + b' ')
    checks = '\n'.join(f'check("{name}", expected: {str(expected).lower()})' for name, _, expected in cases)
    main = '''import Foundation
func check(_ name: String, expected: Bool) {
    let root = URL(fileURLWithPath: CommandLine.arguments[1])
    do {
        let update = try IntelUpdateChannel.verify(
            data: Data(contentsOf: root.appendingPathComponent(name + ".json")),
            signature: Data(contentsOf: root.appendingPathComponent(name + ".sig")),
            tag: CommandLine.arguments[2])
        precondition(expected, "Accepted invalid fixture: " + name)
        precondition(update.appManifest.version == update.version)
        precondition(!update.isNewer(than: update.version, revision: update.build_revision))
        precondition(update.isNewer(than: update.version, revision: update.build_revision - 1))
        precondition(IntelUpdateChannel.verifyApp(at: URL(fileURLWithPath: CommandLine.arguments[3]), update: update))
        let wrongRevision = try JSONDecoder().decode(IntelSignedUpdate.self,
            from: Data(contentsOf: root.appendingPathComponent("revision.json")))
        precondition(!IntelUpdateChannel.verifyApp(at: URL(fileURLWithPath: CommandLine.arguments[3]), update: wrongRevision))
    } catch {
        precondition(!expected, "Rejected valid fixture: " + String(describing: error))
    }
}
let releaseTag = try IntelUpdateChannel.releaseTag(from:
    URL(string: "https://github.com/lzq420241/chime/releases/tag/" + CommandLine.arguments[2])!)
precondition(releaseTag == CommandLine.arguments[2])
for value in [
    "https://github.com/tyrchen/chime/releases/tag/" + CommandLine.arguments[2],
    "https://example.com/lzq420241/chime/releases/tag/" + CommandLine.arguments[2],
    "http://github.com/lzq420241/chime/releases/tag/" + CommandLine.arguments[2],
    "https://github.com/lzq420241/chime/releases/tag/v0.21.0",
    "https://github.com/lzq420241/chime/releases/tag/" + CommandLine.arguments[2] + "?other=1"
] {
    var accepted = false
    do { _ = try IntelUpdateChannel.releaseTag(from: URL(string: value)!); accepted = true }
    catch { }
    precondition(!accepted, "Accepted an invalid release redirect: " + value)
}
''' + checks + '\nprint("INTEL_UPDATER_TESTS_PASSED")\n'
    (tmp/'main.swift').write_text(main)
    subprocess.run(['swiftc','-module-cache-path',str(tmp/'module-cache'),'-o',str(tmp/'verify'),str(tmp/'Manifest.swift'),str(tmp/'IntelUpdateChannel.swift'),str(tmp/'main.swift')],check=True)
    subprocess.run([str(tmp/'verify'),str(tmp),manifest['release_tag'],app],check=True)
