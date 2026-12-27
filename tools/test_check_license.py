"""Regression tests for the licensing gate (standard library only)."""
import subprocess
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile
import check_license as gate


class LicenceGateTests(unittest.TestCase):
    def test_source(self):
        self.assertEqual(gate.check_source(gate.ROOT), [])

    def test_first_party_legacy_declarations(self):
        for text in (
            "The editor's MIT license covers its code.",
            "SPDX-License-Identifier: MIT",
            "SPDX-License-Identifier: GPL-3.0",
            "Licensed under OREV Community License 1.1",
            "The project uses Apache-2.0.",
            "Polar Mapper is open-source.",
        ):
            with self.subTest(text=text):
                self.assertTrue(gate.check_text("reference/old.html", text.encode()))

    def test_known_third_party_notices(self):
        for line in gate.THIRD_PARTY_LINES:
            self.assertEqual(gate.check_text("THIRD-PARTY.md", line.encode()), [])
            self.assertTrue(gate.check_text("IMAGERY.md", line.encode()))
        for path in ("DEPENDENCIES.txt", "assets/fonts/NotoSansJP-OFL.txt", "DATA-RIGHTS.txt"):
            self.assertEqual(gate.check_text(path, (gate.ROOT / path).read_bytes()), [])

    def test_dependency_inventory_not_first_party(self):
        original = (gate.ROOT / "DEPENDENCIES.txt").read_bytes()
        self.assertTrue(gate.check_text("DEPENDENCIES.txt", original + b"\nPolar Mapper is MIT licensed.\n"))

    def test_licence_body_and_schedule_tampering(self):
        original = (gate.ROOT / "LICENSE").read_bytes()
        self.assertEqual(gate.check_text("LICENSE", original), [])
        self.assertTrue(gate.check_text("LICENSE", original.replace(b"Schedule A", b"Schedule B", 1)))

    def test_package_checks(self):
        with tempfile.TemporaryDirectory() as temp:
            stage = Path(temp) / "dist"
            stage.mkdir()
            for name, source in gate.PACKAGE_FILES.items():
                (stage / name).write_bytes((gate.ROOT / source).read_bytes())
            (stage / "PolarMapper-x64.exe").write_bytes(("test fixture: " + gate.NAME + " • third-party font MIT License").encode())
            self.assertEqual(gate.check_package(gate.ROOT, stage), [])
            archive = Path(temp) / "test.zip"
            with ZipFile(archive, "w") as z:
                for p in stage.iterdir():
                    z.write(p, p.name)
            self.assertEqual(gate.check_package(gate.ROOT, archive), [])
            # A stale copied document is refused independently of source checks.
            with (stage / "IMAGERY.md").open("ab") as f:
                f.write(b"\nThe editor's MIT license covers its code.\n")
            failures = gate.check_package(gate.ROOT, stage)
            self.assertTrue(any("obsolete" in e for e in failures))
            self.assertTrue(any("differs" in e for e in failures))
            with ZipFile(archive, "w") as z:
                for p in stage.iterdir():
                    z.write(p, p.name)
            self.assertTrue(gate.check_package(gate.ROOT, archive))
            (stage / "NOTICE").unlink()
            self.assertTrue(any("NOTICE" in e for e in gate.check_package(gate.ROOT, stage)))

    def test_generated_zip_at_source_root(self):
        # Exercise the actual Windows workflow layout, with the ZIP generated
        # in the same directory whose source files are scanned by the gate.
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for name, data in gate.source_files(gate.ROOT).items():
                target = root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
            archive = root / "PolarMapper-test-Windows-x64.zip"
            with ZipFile(archive, "w") as z:
                for name, source in gate.PACKAGE_FILES.items():
                    z.write(root / source, name)
                z.writestr("PolarMapper-x64.exe", gate.NAME)
            (root / "SHA256SUMS.txt").write_text("generated checksum\n")
            self.assertEqual(gate.check_source(root), [])
            self.assertEqual(gate.check_package(root, archive), [])
            subprocess.run(["git", "init", "-q", str(root)], check=True)
            self.assertEqual(gate.check_source(root), [])
            self.assertEqual(gate.check_package(root, archive), [])
            # A deliberately tracked generated archive cannot hide behind the
            # ignore rule; the source check must still classify/review it.
            subprocess.run(["git", "-C", str(root), "add", "-f", archive.name], check=True)
            self.assertTrue(any(archive.name in error for error in gate.check_source(root)))

    def test_executable_licence(self):
        from io import BytesIO
        self.assertEqual(gate.check_executable(BytesIO(gate.NAME.encode() + b" MIT License")), [])
        self.assertTrue(gate.check_executable(BytesIO(b"OREV Community License 1.1")))
        self.assertTrue(gate.check_executable(BytesIO(gate.NAME.encode() + b" LicenseRef-OREV")))
        self.assertTrue(gate.check_executable(BytesIO(b"x" * (1024 * 1024 - 10) + b"OREV Community License")))

    def test_archive_path_safety(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp) / "bad.zip"
            with ZipFile(p, "w") as z:
                z.writestr("../LICENSE", "unsafe")
            with self.assertRaises(ValueError):
                gate.package_files(p)


if __name__ == "__main__":
    unittest.main()
