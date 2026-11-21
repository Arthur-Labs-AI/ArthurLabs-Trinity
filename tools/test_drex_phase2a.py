import hashlib
import json
from collections import Counter
from pathlib import Path
import tempfile
import unittest

import drex_phase2a as diagnostic


class Phase2ATests(unittest.TestCase):
    def setUp(self):
        self.rows = diagnostic.load_corpus(diagnostic.CORPUS)
        self.digest = hashlib.sha256(diagnostic.CORPUS.read_bytes()).hexdigest()

    def test_primary_coverage_and_blind_review(self):
        self.assertEqual(Counter(row["language"] for row in self.rows.values()),
                         {"en": 50, "bg": 48, "mixed": 18})
        for language in diagnostic.MAIN_LANGUAGES:
            rows = [row for row in self.rows.values() if row["language"] == language]
            self.assertEqual({row["kind"] for row in rows}, set(diagnostic.KINDS))
            for kind in diagnostic.DIRECTIONAL:
                self.assertEqual({row["direction"] for row in rows if row["kind"] == kind},
                                 {"a_to_b", "b_to_a"})
        packet = diagnostic.blind(self.rows, self.digest, 15, False)
        self.assertEqual(len(packet["cases"]), 98)
        for case in packet["cases"]:
            self.assertEqual(set(case), {"id", "a", "b", "kind", "direction", "rationale"})
            self.assertIsNone(case["kind"])
            self.assertIsNone(case["rationale"])

    def test_failed_and_unattempted_cases_are_distinct_from_no_relation(self):
        def observed(case, detail, confidence):
            return {"id": case, "semantic": {
                "judgement": {"verdict": {"state": "classified", "detail": detail},
                              "confidence": {"self_reported": confidence}},
                "drex_scores": {"margin": .25, "probabilities": {}},
            }}

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "predictions.jsonl"
            plan = {"approval_digest": "synthetic",
                    "plan": {"corpus_sha256": self.digest,
                             "descriptor": {"model": "drex-max-v1.1"},
                             "requests": [[case, "fake"] for case in self.rows]}}
            rows = [plan, observed("seed-07", {"outcome": "relation", "kind": "extends",
                                              "direction": "b_to_a"}, .95),
                    observed("seed-01", {"outcome": "no_relation"}, .8),
                    {"id": "seed-02", "failure": "budget"}]
            path.write_text("".join(json.dumps(row) + "\n" for row in rows))
            path.with_name("spend.jsonl").write_text(
                '{"state":"reserved","number":1,"reserved_microusd":7865}\n'
                '{"state":"reconciled","number":1,"input_tokens":200,"output_tokens":4,"estimated_microusd":6}\n'
                '{"state":"standing_denied","case":"seed-02"}\n')
            report = diagnostic.score(self.rows, self.digest, path)
        primary = report["primary"]
        self.assertEqual(primary["recorded"], 3)
        self.assertEqual(primary["scored"], 2)
        self.assertEqual(primary["kind_accuracy"], diagnostic.rate(1, 2))
        self.assertEqual(primary["direction_given_correct_kind"], diagnostic.rate(0, 1))
        self.assertEqual(primary["confusion_matrix"]["duplicates"]["no_relation"], 1)
        self.assertEqual(primary["overconfident_error_ids_at_0_90"], ["seed-07"])
        self.assertEqual(report["optional_mixed_robustness"]["planned"], 18)
        self.assertEqual(report["usage"]["settled_configured_rate_microusd"], 6)


if __name__ == "__main__":
    unittest.main()
