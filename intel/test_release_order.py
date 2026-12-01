import unittest
from release_order import should_mark_latest


def release(tag, draft=False, prerelease=False):
    return {'tag_name': tag, 'draft': draft, 'prerelease': prerelease}


class LatestIntelReleaseTest(unittest.TestCase):
    def test_backport_does_not_demote_latest(self):
        self.assertFalse(should_mark_latest('intel-v0.20.0-r9', [release('intel-v0.21.0-r1')]))

    def test_revision_and_numeric_versions_advance(self):
        self.assertTrue(should_mark_latest('intel-v0.21.0-r2', [release('intel-v0.21.0-r1')]))
        self.assertTrue(should_mark_latest('intel-v0.10.0-r1', [release('intel-v0.9.0-r9')]))

    def test_drafts_prereleases_and_arm_tags_do_not_block(self):
        self.assertTrue(should_mark_latest('intel-v0.21.0-r2', [
            release('intel-v9.0.0-r1', draft=True),
            release('intel-v9.0.0-r1', prerelease=True), release('v99.0.0')]))


if __name__ == '__main__':
    unittest.main()
