#!/usr/bin/env python3
"""Resolve a stable upstream release and its immutable source commit."""
import json
import os
import re
import urllib.error
import urllib.request
from pathlib import Path

UPSTREAM = 'tyrchen/chime'

def api(path, optional=False):
    headers = {'Accept': 'application/vnd.github+json', 'User-Agent': 'chime-intel-release'}
    if os.getenv('GH_TOKEN'):
        headers['Authorization'] = 'Bearer ' + os.environ['GH_TOKEN']
    try:
        with urllib.request.urlopen(urllib.request.Request('https://api.github.com' + path, headers=headers), timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        if optional and error.code == 404:
            return None
        raise

def discover(tag='', revision='1', repository='lzq420241/chime'):
    if not re.fullmatch(r'[1-9][0-9]{0,5}', revision):
        raise ValueError('Revision must be a positive integer')
    if tag and not re.fullmatch(r'v[0-9]+\.[0-9]+\.[0-9]+', tag):
        raise ValueError('Only stable semantic-version tags are supported')
    release = api(f'/repos/{UPSTREAM}/releases/' + ('tags/' + tag if tag else 'latest'))
    tag = release['tag_name']
    if release['draft'] or release['prerelease'] or not re.fullmatch(r'v[0-9]+\.[0-9]+\.[0-9]+', tag):
        raise ValueError('Not an upstream stable release')
    reference = api(f'/repos/{UPSTREAM}/git/ref/tags/{tag}')['object']
    for _ in range(5):
        if reference['type'] == 'commit':
            break
        if reference['type'] != 'tag':
            raise ValueError('Release does not resolve to a commit')
        reference = api(f'/repos/{UPSTREAM}/git/tags/{reference["sha"]}')['object']
    if reference['type'] != 'commit' or not re.fullmatch('[0-9a-f]{40}', reference['sha']):
        raise ValueError('Invalid upstream source commit')
    name = f'Chime-app-{tag}-macos-arm64.zip'
    asset = next(a for a in release['assets'] if a['name'] == name)
    digest = asset.get('digest', '')
    if not re.fullmatch('sha256:[0-9a-f]{64}', digest):
        raise ValueError('Upstream resource archive has no SHA-256 digest')
    expected_url = f'https://github.com/{UPSTREAM}/releases/download/{tag}/{name}'
    if asset['browser_download_url'] != expected_url:
        raise ValueError('Unexpected upstream resource URL')
    own_tag = f'intel-{tag}-r{revision}'
    existing = api(f'/repos/{repository}/releases/tags/{own_tag}', optional=True)
    published = existing is not None and not existing['draft']
    return {
        'upstream_repository': UPSTREAM, 'upstream_tag': tag, 'upstream_sha': reference['sha'],
        'resource_url': expected_url, 'resource_sha256': digest.removeprefix('sha256:'),
        'version': tag[1:], 'revision': int(revision), 'release_tag': own_tag,
        'repository': repository, 'build_needed': not published,
        'model_version': '0.17.1',
        'model_sha256': 'aa8b4e8a09bb1de84b7e0352e6f1116fffdfcbe24580518598a9153bc60d0bae',
        'model_archive_sha256': 'c7650720d57af1e1dbc5247748af73954e31623a0a8da7294135a6cf3e9e78dd',
    }

if __name__ == '__main__':
    metadata = discover(os.getenv('UPSTREAM_TAG', ''), os.getenv('BUILD_REVISION', '1'), os.getenv('GITHUB_REPOSITORY', 'lzq420241/chime'))
    Path('release-metadata.json').write_text(json.dumps(metadata, indent=2) + '\n')
    if os.getenv('GITHUB_OUTPUT'):
        with open(os.environ['GITHUB_OUTPUT'], 'a') as out:
            for key in ('upstream_sha', 'release_tag'):
                out.write(f'{key}={metadata[key]}\n')
            out.write(f'build_needed={str(metadata["build_needed"]).lower()}\n')
    print(json.dumps(metadata, indent=2))
