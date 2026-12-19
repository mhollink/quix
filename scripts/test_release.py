"""Exercise metadata checks, archive contents and the publication manifest."""

import hashlib
import os
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from release import TARGETS, asset_name, checksums, package, validate


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.version = "1.2.3"
        self.write("Cargo.toml", '[package]\nversion = "1.2.3"\n')
        self.write("Cargo.lock", '[[package]]\nname = "quix"\nversion = "1.2.3"\n')
        self.write("wasm/Cargo.toml", '[package]\nversion = "1.2.3"\n')
        self.write("wasm/Cargo.lock", '[[package]]\nname = "quix"\nversion = "1.2.3"\n[[package]]\nname = "quix-wasm"\nversion = "1.2.3"\n')
        self.write("release-notes/v1.2.3.md", "Approved.\n")
        self.write("README.md", "Read me.\n")
        self.write("SPEC.md", "Rules.\n")
        self.write("examples/hello.qx", "000010 Hello;\n")

    def write(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")
        return path

    def test_validate_rejects_wrong_tag(self):
        self.assertEqual(validate(self.root, "v1.2.3"), self.version)
        with self.assertRaisesRegex(ValueError, "does not match"):
            validate(self.root, "v1.2.4")

    def test_validate_rejects_missing_notes(self):
        (self.root / "release-notes/v1.2.3.md").unlink()
        with self.assertRaisesRegex(ValueError, "Missing release notes"):
            validate(self.root)

    def test_validate_rejects_wasm_version_and_lock_drift(self):
        self.write("wasm/Cargo.toml", '[package]\nversion = "1.2.4"\n')
        with self.assertRaisesRegex(ValueError, "versions must agree"):
            validate(self.root)
        self.write("wasm/Cargo.toml", '[package]\nversion = "1.2.3"\n')
        self.write("wasm/Cargo.lock", '[[package]]\nname = "quix"\nversion = "1.2.2"\n')
        with self.assertRaisesRegex(ValueError, "does not match the release version"):
            validate(self.root)

    def test_archive_contains_binary_and_exact_example_bytes(self):
        for target in ("x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc"):
            with self.subTest(target=target):
                binary = "quix.exe" if "windows" in target else "quix"
                path = self.write(f"target/{target}/release/{binary}", "test binary")
                path.chmod(0o755)
                with patch("release.subprocess.check_output", side_effect=["Quix 1.2.3\n", "Hello World!\n"]):
                    archive_path = package(self.root, target, self.version)
                self.assertEqual(archive_path.name, asset_name(self.version, target))
                expected = {binary, "README.md", "SPEC.md", "examples/hello.qx"}
                if "windows" in target:
                    with zipfile.ZipFile(archive_path) as archive:
                        self.assertEqual(set(archive.namelist()), expected)
                        self.assertEqual(archive.read("examples/hello.qx"), b"000010 Hello;\n")
                else:
                    with tarfile.open(archive_path) as archive:
                        self.assertEqual(set(archive.getnames()), expected)
                        self.assertEqual(archive.extractfile("examples/hello.qx").read(), b"000010 Hello;\n")
                        # Windows cannot represent POSIX executable permissions.
                        if os.name != "nt":
                            self.assertTrue(archive.getmember(binary).mode & 0o111)

    def test_checksums_require_every_target_and_no_unexpected_assets(self):
        directory = self.root / "release-assets"
        directory.mkdir()
        with self.assertRaisesRegex(ValueError, "missing:"):
            checksums(directory, self.version)
        for target in TARGETS:
            (directory / asset_name(self.version, target)).write_bytes(target.encode())
        extra = directory / "unapproved.txt"
        extra.touch()
        with self.assertRaisesRegex(ValueError, "unexpected:"):
            checksums(directory, self.version)
        extra.unlink()
        manifest = checksums(directory, self.version)
        lines = manifest.read_text(encoding="ascii").splitlines()
        self.assertEqual(len(lines), len(TARGETS))
        for line in lines:
            digest, name = line.split("  ")
            self.assertEqual(digest, hashlib.sha256((directory / name).read_bytes()).hexdigest())


if __name__ == "__main__":
    unittest.main()
