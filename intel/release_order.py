"""Keep the public latest redirect on the newest Intel version, including revisions."""
import re


def intel_release_rank(tag):
    match = re.fullmatch(r'intel-v([0-9]+)\.([0-9]+)\.([0-9]+)-r([1-9][0-9]*)', tag)
    return tuple(map(int, match.groups())) if match else None


def should_mark_latest(tag, releases):
    rank = intel_release_rank(tag)
    if rank is None:
        raise ValueError('Not an Intel release tag')
    published = [intel_release_rank(r['tag_name']) for r in releases
                 if not r['draft'] and not r['prerelease']]
    return rank >= max((r for r in published if r is not None), default=(0, 0, 0, 0))
