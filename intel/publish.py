#!/usr/bin/env python3
"""Upload into a draft first: only a complete release is visible to the updater."""
import json
import os
import subprocess
from pathlib import Path
from release_order import should_mark_latest

repository = os.environ['GITHUB_REPOSITORY']
tag = os.environ['RELEASE_TAG']
files = Path('release-files')
manifest = json.loads((files / 'intel-update.json').read_text())
assert tag == manifest['release_tag']
provenance = json.loads((files / 'provenance.json').read_text())
notes = f'''Chime Intel CPU experimental build, macOS 15.0+, x86_64.

Upstream: [{provenance['upstream_tag']}](https://github.com/tyrchen/chime/releases/tag/{provenance['upstream_tag']})
Source commit: `{provenance['upstream_sha']}`
Intel revision: {provenance['revision']}

Download **Intel-Installer.zip** for the first installation or migration from the old experimental build. Run `install-intel.command`; it reuses the verified 0.17.1 model, preserves backups, and enables the fork update channel.

Subsequent app updates use **only lzq420241/chime Intel Releases**. The app verifies an embedded Ed25519 key, the ZIP SHA-256, x86_64 architecture, bundle version and codesign integrity. There is no ARM fallback. Update checks run daily; installation asks for confirmation. Models/voice/packs are pinned and do not follow upstream automatically.

Starting with intel-v0.21.0-r2, clients resolve the public Release page directly, avoiding GitHub's anonymous REST API quota. If r1 currently reports an API-limit error, retry its Check for Updates after the quota resets to install this revision.

Candidate progress: the Intel candidate panel shows a small spinner while the current input generation has queued or executing candidate adjustments, and hides it when work finishes. There is no visible status text or candidate movement. Commit/cancel, candidate selection locks, deactivation, timeout and recovered worker failures clear the indicator; an older job cannot hide a newer job's progress. Publication requires the real CPU-model progress probe in addition to the candidate/session regression tests.

Candidate adjustment starts after a 55 ms dispatch-relative typing pause. A worker notification delivers ready candidates to the active panel, with background polling still available for ghost suggestions and fallback. The CPU model keeps the dequantized token embeddings resident and shares them with the tied output projection. The lexicon avoids allocating temporary n-gram keys. Contextual results can improve the first candidate after the GPU freeze window, while explicit candidate navigation locks the list. Key commits do not consume undisplayed results. Synthetic delayed-result tests and real-model session/context/selection tests must pass before publishing. These changes do not guarantee that every host app exposes surrounding text.\n\nThe app is ad-hoc signed, not Apple notarized. CPU decoding and signed updater tests passed in CI; real macOS input-field interaction still needs user validation. See `provenance.json`, `model-probe.log`, `SHA256SUMS.txt`, and the patched source archive.
'''
Path('release-notes.md').write_text(notes)
def gh(*args):
    return subprocess.check_output(['gh', *args], text=True)
try:
    existing = json.loads(gh('api', f'repos/{repository}/releases/tags/{tag}'))
except subprocess.CalledProcessError:
    existing = None
if existing and not existing['draft']:
    raise SystemExit('Release already published; increase Intel revision rather than replacing trusted assets.')
if not existing:
    gh('release', 'create', tag, '--repo', repository, '--target', os.environ['AUTOMATION_COMMIT'],
       '--title', f'Chime {tag} · Intel CPU', '--notes-file', 'release-notes.md', '--draft')
else:
    gh('release', 'edit', tag, '--repo', repository, '--notes-file', 'release-notes.md')
gh('release', 'upload', tag, '--repo', repository, '--clobber', *[str(p) for p in files.iterdir() if p.is_file()])
releases = json.loads(gh('api', f'repos/{repository}/releases?per_page=100'))
latest = should_mark_latest(tag, releases)
gh('release', 'edit', tag, '--repo', repository, '--draft=false', '--latest=' + str(latest).lower())
print(f'Published https://github.com/{repository}/releases/tag/{tag}')
