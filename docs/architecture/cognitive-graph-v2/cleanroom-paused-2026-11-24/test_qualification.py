"""Scope and read-only regressions for the saved qualification commands."""

import argparse
import json
import re
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from export import QUERIES
from qualification import CAMPAIGN, project_database


class QualificationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.database = self.root / "saved #?.db"
        with sqlite3.connect(self.database) as db:
            db.executescript("""
                CREATE TABLE projects (id);
                CREATE TABLE knowledge_objects (id, project_id, title, body, current_revision_id);
                CREATE TABLE unrelated_credentials (secret);
                INSERT INTO unrelated_credentials VALUES ('credential-must-stay-local');
            """)
            schema = CAMPAIGN.parents[3] / "apps/arthur/src-tauri/src/storage"
            for migration in range(13, 19):
                text = (schema / f"cg2_v{migration}.sql").read_text(encoding="utf-8")
                # Use the real table definitions without mutation triggers.
                for statement in re.findall(
                    r"^CREATE TABLE cg2_.*?^\)(?: STRICT)?;",
                    text,
                    re.MULTILINE | re.DOTALL,
                ):
                    db.execute(statement)
            for project in ("selected", "other-project"):
                self.add_project(db, project)

    def add_project(self, db, project):
        object_id = f"object-{project}"
        revision = f"revision-{project}"
        run = project.ljust(64, "_")
        relation = f"relation-{project}"
        job = f"job-{project}"
        snapshot = json.dumps(
            {
                "key": {"project": project, "object": object_id, "revision": revision},
                "claims": [{"id": f"claim-{project}"}],
                "status": "ready",
            }
        )
        accounting = '{"input_tokens":7,"failure":null}'
        diagnostic = '{"index":{"requests":2,"reported_tokens":8}}'
        rows = {
            "projects": (project,),
            "knowledge_objects": (
                object_id,
                project,
                f"title-{project}",
                f"text-{project}",
                revision,
            ),
            "cg2_embeddings": (
                project,
                object_id,
                f"claim-{project}",
                revision,
                1,
                "a" * 64,
                "template",
                "b" * 64,
                1,
                b"abcd",
                None,
            ),
            "cg2_claim_projections": (
                project,
                object_id,
                revision,
                "c" * 64,
                "extractor",
                snapshot,
            ),
            "cg2_semantic_runs": (run, project, "{}", 0, 0, 1),
            "cg2_semantic_requests": (
                run,
                run,
                "one",
                "finished",
                "[]",
                0,
                0,
                0,
                accounting,
                0,
            ),
            "cg2_semantic_observations": (run, "candidate", "{}"),
            "cg2_verification_attempts": (
                run,
                run,
                "candidate",
                "provider",
                "finished",
                0,
                0,
                "{}",
                None,
            ),
            "cg2_claim_relations": (
                relation,
                project,
                "low",
                "up",
                1,
                '{"status":"suggested","reason":"grounded"}',
            ),
            "cg2_relation_history": (relation, 1, "{}"),
            "cg2_evolution_projects": (project, 1, 1),
            "cg2_evolution_jobs": (
                job,
                project,
                object_id,
                1,
                1,
                "completed",
                1,
                0,
                "{}",
                None,
                None,
            ),
            "cg2_evolution_attempts": (job, 1, "completed", diagnostic),
            "cg2_discovery_deltas": (
                project,
                object_id,
                "d" * 64,
                1,
                "cg2.discovery.2",
            ),
            "cg2_evolution_sources": (project, object_id, 1, 0, "created", None),
        }
        for table, values in rows.items():
            placeholders = ", ".join("?" for _ in values)
            db.execute(f"INSERT INTO {table} VALUES ({placeholders})", values)

    def invoke(
        self, script, *arguments, project="selected", output="export", check=True
    ):
        return subprocess.run(
            [
                sys.executable,
                "-B",
                str(CAMPAIGN / script),
                "--database",
                str(self.database),
                "--project",
                project,
                "--output-dir",
                str(self.root / output),
                *arguments,
            ],
            check=check,
            capture_output=True,
            text=True,
        )

    def test_export_filters_all_tables_and_omits_secrets_and_vectors(self):
        audit = self.root / "graph-generation-selected.jsonl"
        audit.write_text(
            json.dumps(
                {
                    "project_id": "selected",
                    "operation": "cg2.semantic.test.1",
                    "token": "private-token",
                    "event": {
                        "state": "response",
                        "usage": {"input_tokens": 3, "private": "private-token"},
                    },
                }
            )
            + "\n",
            encoding="utf-8",
        )
        self.invoke(
            "export.py", "--include-source-evidence", "--audit-dir", str(self.root)
        )
        destination = self.root / "export"
        for name in QUERIES:
            with self.subTest(table=name):
                payload = (destination / f"{name}.json").read_text(encoding="utf-8")
                self.assertEqual(len(json.loads(payload)), 1)
                self.assertNotIn("other-project", payload)
        self.assertNotIn(
            "private-token", (destination / "audit.json").read_text(encoding="utf-8")
        )
        self.assertFalse((destination / "unrelated_credentials.json").exists())
        embedding = json.loads(
            (destination / "embeddings.json").read_text(encoding="utf-8")
        )[0]
        self.assertEqual(embedding["vector_bytes"], 4)
        self.assertNotIn("vector", embedding)
        self.assertEqual(
            json.loads((destination / "project.json").read_text()),
            {"project_id": "selected"},
        )

    def test_progress_and_usage_are_project_scoped(self):
        for script in ("pulse", "status", "usage"):
            self.invoke(f"{script}.py")
        results = {}
        for script in ("pulse", "status", "usage"):
            results[script] = json.loads(
                (self.root / "export" / f"{script}.json").read_text()
            )
        self.assertEqual(results["pulse"]["jobs"], [["completed", 1]])
        self.assertEqual(results["status"]["dirty"], 1)
        self.assertEqual(results["status"]["s1"], 1)
        self.assertEqual(results["status"]["pairs"], 1)
        self.assertEqual(results["usage"]["drex"]["input_tokens"], 7)
        self.assertEqual(results["usage"]["openai_embeddings"]["requests"], 2)
        self.assertNotIn("durable_ledger", results["usage"])

    def test_export_requires_opt_in_valid_project_and_new_destination(self):
        for flags, project in (
            ((), "selected"),
            (("--include-source-evidence",), "../escape"),
            (("--include-source-evidence",), "unknown"),
        ):
            result = self.invoke("export.py", *flags, project=project, check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((self.root / "export").exists())
        self.invoke("export.py", "--include-source-evidence")
        self.assertNotEqual(
            self.invoke(
                "export.py", "--include-source-evidence", check=False
            ).returncode,
            0,
        )

    def test_database_is_read_only(self):
        args = argparse.Namespace(database=self.database, project="selected")
        original = self.database.read_bytes()
        with project_database(args) as db, self.assertRaises(sqlite3.OperationalError):
            db.execute("DELETE FROM projects")
        self.assertEqual(self.database.read_bytes(), original)

    def test_audit_for_a_different_project_is_rejected(self):
        (self.root / "graph-generation-selected.jsonl").write_text(
            '{"project_id":"other-project"}\n', encoding="utf-8"
        )
        result = self.invoke(
            "export.py",
            "--include-source-evidence",
            "--audit-dir",
            str(self.root),
            check=False,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.root / "export").exists())

    def test_grounded_report_rejects_an_unscoped_legacy_snapshot(self):
        (self.root / "cg2_claim_relations.json").write_text(
            '[{"project_id":"other-project"}]', encoding="utf-8"
        )
        result = subprocess.run(
            [
                sys.executable,
                "-B",
                str(CAMPAIGN / "new-grounded.py"),
                "--snapshot-dir",
                str(self.root),
                "--project",
                "selected",
                "--output-dir",
                str(self.root / "reports"),
            ],
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.root / "reports").exists())


if __name__ == "__main__":
    unittest.main()
