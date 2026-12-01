#!/usr/bin/env python3
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parent.parent
meta = json.loads((root / 'release-metadata.json').read_text())
out = root / 'dist/intel'
name = f'Chime-{meta["release_tag"]}-macos-x86_64.zip'
archive = out / name
manifest = {
    'channel': 'lzq420241/chime:intel-cpu', 'architecture': 'x86_64',
    'minimum_macos': '15.0', 'release_tag': meta['release_tag'],
    'build_revision': meta['revision'], 'version': meta['version'],
    'app_zip_url': f'https://github.com/{meta["repository"]}/releases/download/{meta["release_tag"]}/{name}',
    'app_zip_sha256': hashlib.file_digest(archive.open('rb'), 'sha256').hexdigest(),
    'app_zip_bytes': archive.stat().st_size, 'base_model_version': meta['model_version'],
}
(out / 'intel-update.json').write_text(json.dumps(manifest, sort_keys=True, separators=(',', ':')) + '\n')
