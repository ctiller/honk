"""Component checks for corrupt evidence and incomplete measurement runs.

Run with python3 -m unittest discover -s crates/honk0/examples -p 'test_source_coverage.py'.
These checks do not establish language acceptance contracts.
"""
import copy
import json
import os
from pathlib import Path
import struct
import tempfile
import unittest

import run_source_coverage as collector
import source_coverage_report as coverage


class EvidenceChecks(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / "input.honk").write_text("example\n")
        self.manifest = {"version": 1, "files": [{"path": "input.honk",
                         "fnv1a64": coverage.fingerprint(self.root / "input.honk")}],
                         "sites": [{"id": 0, "file": "input.honk", "line": 1,
                                    "column": 1, "kind": "statement", "origin": "runtime",
                                    "emitted": True}]}

    def profile(self, name="profile", manifest=None, counts=(7,), endian=1):
        data = json.dumps(self.manifest if manifest is None else manifest).encode()
        raw = b"HNKCOV1" + bytes([endian]) + struct.pack("<QQ", len(counts), len(data)) + data
        raw += b"\0" * (-len(raw) % 8)
        raw += struct.pack(("<" if endian == 1 else ">") + f"{len(counts)}Q", *counts)
        path = self.root / name
        path.write_bytes(raw)
        return path

    def test_endian_merge_and_source_identity(self):
        paths = [self.profile(), self.profile("big", counts=(11,), endian=2)]
        result = coverage.report(paths, source_root=self.root)
        self.assertEqual(result["records"][0]["hits"], 18)
        self.assertEqual(result["by_origin"]["runtime"]["hit"], 1)
        (self.root / "input.honk").write_text("changed\n")
        with self.assertRaisesRegex(ValueError, "fingerprint changed"):
            coverage.report(paths, source_root=self.root)

    def test_reject_corrupt_site_claims(self):
        mutations = [{"emitted": "yes"}, {"id": True}, {"id": 2}, {"line": -1},
                     {"column": False}, {"file": "missing"}, {"kind": "bogus"},
                     {"origin": "bogus"}, {"emitted": False}]
        for changes in mutations:
            with self.subTest(changes=changes):
                data = copy.deepcopy(self.manifest)
                data["sites"][0].update(changes)
                with self.assertRaises(ValueError):
                    coverage.read(self.profile(manifest=data))

    def test_unmeasured_and_legacy_are_not_promoted(self):
        data = copy.deepcopy(self.manifest)
        data["sites"][0]["emitted"] = False
        del data["sites"][0]["origin"]
        result = coverage.report([self.profile(manifest=data, counts=(0,))])
        self.assertEqual((result["hit"], result["missed"], result["unmeasured"]), (0, 0, 1))
        self.assertIn("legacy/unclassified", result["by_origin"])
        self.assertIsNone(result["hit_fraction_emitted"])

    def test_reject_mixed_and_duplicate_evidence(self):
        first = self.profile()
        hardlink = self.root / "hardlink"
        os.link(first, hardlink)
        with self.assertRaisesRegex(ValueError, "duplicate profile"):
            coverage.report([first, hardlink])
        data = copy.deepcopy(self.manifest)
        data["sites"][0]["origin"] = "ghost"
        with self.assertRaisesRegex(ValueError, "different source inventories"):
            coverage.report([first, self.profile("different", manifest=data)])
        with self.assertRaisesRegex(ValueError, "selected no sites"):
            coverage.report([first], "absent/")
        with self.assertRaisesRegex(ValueError, "no coverage profiles"):
            coverage.report([])

    def test_truncated_trailing_and_invalid_headers(self):
        path = self.profile()
        original = path.read_bytes()
        for invalid in (original[:20], original[:-1], original + b"x",
                        b"INVALID" + original[7:], original[:7] + b"\3" + original[8:]):
            path.write_bytes(invalid)
            with self.assertRaises(ValueError):
                coverage.read(path)

    def test_duplicate_manifest_fields_and_sites(self):
        with self.assertRaisesRegex(ValueError, "duplicate manifest property"):
            json.loads('{"version":1,"version":1}', object_pairs_hook=coverage.unique_object)
        data = copy.deepcopy(self.manifest)
        data["sites"].append({**data["sites"][0], "id": 1})
        with self.assertRaisesRegex(ValueError, "duplicate source site"):
            coverage.read(self.profile(manifest=data, counts=(0, 0)))
        data = copy.deepcopy(self.manifest)
        data["files"].append(data["files"][0])
        with self.assertRaisesRegex(ValueError, "duplicate source"):
            coverage.read(self.profile(manifest=data))

    def test_failed_and_timed_out_commands_retain_logs(self):
        result = collector.execute(["/bin/sh", "-c", "echo evidence; exit 7"],
                                   self.root, self.root, "failure", dict(os.environ), 5)
        self.assertEqual(result["exit"], 7)
        self.assertEqual((self.root / result["stdout"]).read_text(), "evidence\n")
        result = collector.execute(["/bin/sh", "-c", "sleep 10"],
                                   self.root, self.root, "timeout", dict(os.environ), 0.05)
        self.assertEqual(result["interrupted"], "TimeoutExpired")
        self.assertNotEqual(result["exit"], 0)


if __name__ == "__main__":
    unittest.main()
