"""Tests for tools/publish_check.py directory scanning rules."""
import os
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import publish_check


class PublishCheckTests(unittest.TestCase):
    def test_scans_github_dir_and_skips_git_dir(self):
        forbidden = (b"N" + b"BA").decode("ascii")
        with tempfile.TemporaryDirectory() as tmp:
            gh = Path(tmp) / ".github"
            gh.mkdir()
            (gh / "RELEASE_NOTES.md").write_text(
                f"Release notes mentioning {forbidden} by mistake\n",
                encoding="utf-8",
            )
            git_dir = Path(tmp) / ".git"
            git_dir.mkdir()
            (git_dir / "NOTES.md").write_text(
                f"Internal metadata mentioning {forbidden}\n",
                encoding="utf-8",
            )
            (git_dir / "ignored.iso").write_bytes(b"not scanned")

            found = publish_check.offenders(tmp)
            expected_rel = os.path.join(".github", "RELEASE_NOTES.md")
            self.assertEqual(len(found), 1, found)
            self.assertIn(expected_rel, found[0])


if __name__ == "__main__":
    unittest.main()
