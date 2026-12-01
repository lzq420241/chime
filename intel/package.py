#!/usr/bin/env python3
from pathlib import Path
import hashlib
import json
import plistlib
import shutil
import subprocess
import sys
import urllib.request
import zipfile

build = Path(sys.argv[1]).resolve()
metadata = json.loads(Path(sys.argv[2]).read_text())
root = Path(__file__).resolve().parent.parent
out = root / 'dist/intel'
package = out / 'package'
package.mkdir(parents=True, exist_ok=True)
archive = build / 'upstream-resources.zip'
urllib.request.urlretrieve(metadata['resource_url'], archive)
assert hashlib.file_digest(archive.open('rb'), 'sha256').hexdigest() == metadata['resource_sha256']
resources = build / 'upstream-resources'
# Only architecture-independent app resources are copied; never run the ARM executable.
with zipfile.ZipFile(archive) as z:
    for member in z.infolist():
        path = Path(member.filename)
        assert not path.is_absolute() and '..' not in path.parts
    z.extractall(resources)
original = resources / 'Chime.app/Contents'
app = package / 'Chime.app'
(app / 'Contents/MacOS').mkdir(parents=True, exist_ok=True)
shutil.copytree(original / 'Resources', app / 'Contents/Resources', dirs_exist_ok=True,
                ignore=shutil.ignore_patterns('neural', 'mlx.metallib', '._*'))
shutil.copy2(build / 'swift-build/release/ChimeIME', app / 'Contents/MacOS/Chime')
with (build / 'chime-main/macos/Resources/Info.plist').open('rb') as f:
    info = plistlib.load(f)
assert info['CFBundleShortVersionString'] == metadata['version']
info['LSMinimumSystemVersion'] = '15.0'
info['ChimeIntelRevision'] = metadata['revision']
info['ChimeUpdateChannel'] = 'lzq420241/chime:intel-cpu'
with (app / 'Contents/Info.plist').open('wb') as f:
    plistlib.dump(info, f)
subprocess.run(['codesign', '--force', '--deep', '--sign', '-', str(app)], check=True)
for filename in ('install-intel.command', 'fetch-model.command'):
    shutil.copy2(root / 'intel' / filename, package / filename)
    (package / filename).chmod(0o755)
shutil.copy2(root / 'intel/INSTALL.md', package / 'README.md')
metadata['automation_commit'] = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip()
metadata['mlx_commit'] = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=build / 'mlx', text=True).strip()
(out / 'provenance.json').write_text(json.dumps(metadata, indent=2) + '\n')
print('Packaged x86_64 application with fixed Intel update channel.')
