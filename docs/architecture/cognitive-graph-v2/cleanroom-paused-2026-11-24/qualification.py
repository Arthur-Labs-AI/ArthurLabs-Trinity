"""Read-only, project-scoped inputs shared by the saved qualification tools."""

import argparse
import json
import os
import re
import sqlite3
from contextlib import contextmanager
from pathlib import Path

CAMPAIGN = Path(__file__).resolve().parent


def database_arguments(parser):
    parser.add_argument("--database", required=True, type=Path)
    parser.add_argument("--project", required=True, type=project_id)
    parser.add_argument(
        "--audit-dir", type=Path, help="Directory containing the project audit log"
    )


def project_id(value):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", value):
        raise argparse.ArgumentTypeError("invalid project ID")
    return value


@contextmanager
def project_database(args):
    path = args.database.resolve(strict=True)
    if not path.is_file():
        raise ValueError("database must be a regular file")
    db = sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)
    try:
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA query_only=ON")
        db.execute("BEGIN")
        if (
            db.execute(
                "SELECT 1 FROM projects WHERE id = ?", (args.project,)
            ).fetchone()
            is None
        ):
            raise ValueError("project does not exist in this database")
        yield db
    finally:
        db.close()


def project_audit(args):
    """Expose only diagnostic categories and numeric usage from the project log."""
    if args.audit_dir is None:
        return []
    path = (
        args.audit_dir.resolve(strict=True) / f"graph-generation-{args.project}.jsonl"
    )
    if path.is_symlink() or not path.is_file():
        raise ValueError("expected a regular audit log for the selected project")
    with path.open(encoding="utf-8") as stream:
        records = []
        for line in stream:
            row = json.loads(line)
            if row.get("project_id", args.project) != args.project:
                raise ValueError("audit log contains a record for another project")
            event = row["event"]
            operation = row["operation"]
            state = event["state"]
            if not re.fullmatch(r"cg2\.[a-z0-9.-]{1,100}", operation) or state not in {
                "dispatch",
                "response",
                "http_error",
                "request_rejected",
                "validation_failure",
                "evidence_review",
            }:
                raise ValueError("invalid audit event")
            entry = {"state": state}
            if entry["state"] == "response":
                usage = event.get("usage") or {}
                entry["usage"] = {
                    "input_tokens": number(usage, "input_tokens"),
                    "output_tokens": number(usage, "output_tokens"),
                    "cost": number(usage, "cost"),
                    "output_tokens_details": {
                        "reasoning_tokens": number(
                            usage.get("output_tokens_details") or {}, "reasoning_tokens"
                        )
                    },
                    "opencode": {
                        "allowance": number(usage.get("opencode") or {}, "allowance")
                    },
                }
            records.append({"operation": operation, "event": entry})
        return records


def number(record, key):
    value = record.get(key)
    return value if type(value) in (int, float) else 0


def decoded_rows(db, query, project):
    for row in db.execute(query, (project,)):
        result = dict(row)
        for key in result.keys() & {
            "payload",
            "manifest",
            "candidates",
            "accounting",
            "snapshot",
            "plan",
            "diagnostic",
            "previous",
        }:
            if result[key] is not None:
                result[key] = json.loads(result[key])
        yield result


def read_json(directory, filename):
    return json.loads((directory / filename).read_text(encoding="utf-8"))


def project_rows(directory, filename, project):
    rows = read_json(directory, filename)
    if any(row["project_id"] != project for row in rows):
        raise ValueError("snapshot contains records outside the selected project")
    return rows


def require_project_endpoints(observation, project):
    if any(
        observation[side]["snapshot"]["key"]["project"] != project
        for side in ("a", "b")
    ):
        raise ValueError("snapshot contains evidence outside the selected project")


def write_result(directory, filename, content):
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    fd = os.open(directory / filename, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as output:
        output.write(content)


def write_json(directory, filename, payload):
    write_result(
        directory, filename, json.dumps(payload, ensure_ascii=False, indent=2) + "\n"
    )


def report_arguments(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--snapshot-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    return parser
