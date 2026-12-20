"""Run after prepare.py has cached the pinned archives. No network access."""
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest.mock import patch

import prepare


class Integrity(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        for package in ("winscard-0.5.0", "async-dnssd-0.5.1", "ironrdp-egfx-0.6.0"):
            shutil.copyfile(prepare.root / (package + ".crate"), self.root / (package + ".crate"))

    def generate(self):
        with patch.object(prepare, "root", self.root), \
             patch.object(prepare.urllib.request, "urlopen", side_effect=AssertionError), \
             tempfile.TemporaryDirectory(dir=self.root) as stage:
            prepare.prepare(Path(stage))

    def test_repeated_preparation_and_local_drift(self):
        self.generate()
        self.generate()
        manifest = self.root / "winscard-0.5.0" / "Cargo.toml"
        manifest.write_bytes(b"local change")
        with self.assertRaises(ValueError):
            self.generate()
        self.assertEqual(manifest.read_bytes(), b"local change")

    def test_side_by_side_and_patch_integrity(self):
        old = self.root / "ironrdp-egfx-0.6.0-a12"
        old.mkdir()
        marker = old / "existing"
        marker.write_bytes(b"prior version")
        self.generate()
        self.assertEqual(marker.read_bytes(), b"prior version")
        direct = self.root / "ironrdp-egfx-0.6.0-a13/src/client/direct.rs"
        direct.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.generate()
        self.assertEqual(direct.read_bytes(), b"changed")

    def test_corrupt_archive_does_not_publish_other_package(self):
        (self.root / "async-dnssd-0.5.1.crate").write_bytes(b"invalid")
        with self.assertRaises(ValueError):
            self.generate()
        self.assertFalse((self.root / "winscard-0.5.0").exists())


if __name__ == "__main__":
    unittest.main()
