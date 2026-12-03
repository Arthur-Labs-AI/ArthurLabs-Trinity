"""Offline tests for the P6-B custodian interface and crash export."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import p6b_runner as runner


class CustodianTests(unittest.TestCase):
    def test_public_manifest_matches_strict_v13_fields(self):
        manifest = {"schema_version": "arthur.p6b.holdout.1", "sha256": "a" * 64,
                    "case_count": 3, "qualification_criteria": ["\u001f"],
                    "language_distribution": {"english": 1, "bulgarian": 1, "mixed": 1}}
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "manifest.json"
            raw = runner.encode(manifest)
            path.write_bytes(raw)
            data, digest = runner.public_manifest(path)
            self.assertEqual(data, manifest)
            self.assertEqual(digest, runner.digest(path))
            for invalid in [
                raw.replace(b'"case_count": 3', b'"case_count": 3, "case_count": 3'),
                raw.replace(b'"case_count": 3', b'"case_count": 3e0'),
                raw.replace(b'"case_count": 3', b'"case_count": 4'),
                raw.replace(b'\\u001f', b'\\ud800'),
                raw.replace(b'\\u001f', b'\\u2000'),
                b"\xef\xbb\xbf" + raw,
            ]:
                path.write_bytes(invalid)
                with self.assertRaises(ValueError):
                    runner.public_manifest(path)

    def test_shared_consumption_marker_is_write_once(self):
        with tempfile.TemporaryDirectory() as directory:
            marker = Path(directory) / ("a" * 64 + ".json")
            runner.durable_new(marker, b"first freeze\n")
            with self.assertRaises(FileExistsError):
                runner.durable_new(marker, b"different candidate freeze\n")
            self.assertEqual(marker.read_bytes(), b"first freeze\n")

    def test_uncalibrated_plan_cannot_consume_the_package_or_start_native_execution(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / "prepared"
            ledger = root / "ledger"
            output.mkdir(mode=0o700)
            ledger.mkdir(mode=0o700)
            freeze = output / "freeze.json"
            runner.publish(freeze, {
                "candidate_commit": "fixture-commit",
                "public_contract_archive_sha256": runner.CONTRACT_SHA256,
                "plan": {"routing_policy": {"calibration": None}},
            })
            args = SimpleNamespace(approve=runner.APPROVAL, output=output, ledger=ledger,
                                   freeze_sha256=runner.digest(freeze))
            with patch.object(runner, "clean_commit", return_value="fixture-commit"), \
                    patch.object(runner, "invoke") as native:
                with self.assertRaisesRegex(ValueError, "requires validated Drex calibration"):
                    runner.execute(args)
                native.assert_not_called()
            self.assertFalse((output / "started.json").exists())
            self.assertEqual(list(ledger.iterdir()), [])

    def test_crash_exports_last_native_write_and_retains_unsettled_reservation(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            runner.durable_new(root / "freeze.json",
                               runner.encode({"plan": {"case_ids": ["tile", "unstarted"]}}))
            runner.durable_new(root / "started.json", b"{}\n")
            crash = r'''
import json
import os
from pathlib import Path
import sqlite3
import sys
root = Path(sys.argv[1]) / "cases" / "000"
root.mkdir(parents=True)
db = sqlite3.connect(root / "graph.sqlite")
for table, key in [("cg2_claim_projections", "object_id"),
                   ("cg2_semantic_observations", "candidate_id"),
                   ("cg2_claim_relations", "id")]:
    db.execute(f"CREATE TABLE {table} ({key} TEXT, payload TEXT)")
db.execute("CREATE TABLE cg2_verification_attempts (id, candidate_id, state, accounting)")
db.execute("CREATE TABLE cg2_semantic_requests (id, stage, state, reservation, accounting)")
db.execute("INSERT INTO cg2_claim_relations VALUES (?, ?)",
           ("fixture", json.dumps({"id": "fixture", "status": "verified"})))
db.execute("INSERT INTO cg2_verification_attempts VALUES ('x', 'y', 'pending', NULL)")
db.commit()
with (root / "spend.jsonl").open("wb") as file:
    for event in [
        {"state":"reserved","number":1,"stage":"system_one","reserved_microusd":100},
        {"state":"reconciled","number":1,"input_tokens":20,"output_tokens":4,
         "estimated_microusd":15},
        {"state":"reserved","number":2,"stage":"system_two","reserved_microusd":220},
    ]:
        file.write((json.dumps(event) + "\n").encode())
    file.flush()
    os.fsync(file.fileno())
    file.write(b'{"state":"reconc')
    file.flush()
with (root / "events.jsonl").open("w") as file:
    for operation in ["system_one", "input_count", "generation"]:
        file.write(json.dumps({"state":"dispatch_started","operation":operation}) + "\n")
os._exit(91)
'''
            worker = subprocess.run([sys.executable, "-c", crash, str(root)], check=False)
            self.assertEqual(worker.returncode, 91)
            spend = root / "cases" / "000" / "spend.jsonl"
            original = spend.read_bytes()
            runner.recover(SimpleNamespace(output=root))
            result = json.loads((root / "recovery.json").read_bytes())
            self.assertEqual(result["state"], "incomplete")
            self.assertEqual([row["state"] for row in result["cases"]],
                             ["interrupted", "not_started"])
            interrupted = result["cases"][0]
            self.assertTrue(interrupted["torn_journal_tail"])
            native = interrupted["recovered_native_state"]
            self.assertEqual(native["relation_heads"][0]["status"], "verified")
            self.assertEqual(native["verification_attempts"][0]["state"], "pending")
            costs = result["provider_accounting"]
            self.assertEqual(costs["paid_requests_reserved"], 2)
            self.assertEqual(costs["system_one_reservations"], 1)
            self.assertEqual(costs["system_one_dispatch_started"], 1)
            self.assertEqual(costs["generation_reservations"], 1)
            self.assertEqual(costs["generation_dispatch_started"], 1)
            self.assertEqual(costs["input_count_dispatch_started"], 1)
            self.assertEqual(costs["reconciled_microusd"], 15)
            self.assertEqual(costs["held_microusd"], 220)
            self.assertEqual(costs["reported_input_tokens"], 20)
            self.assertEqual(spend.read_bytes(), original)
            before = (root / "recovery.json").read_bytes()
            runner.recover(SimpleNamespace(output=root))
            self.assertEqual((root / "recovery.json").read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
