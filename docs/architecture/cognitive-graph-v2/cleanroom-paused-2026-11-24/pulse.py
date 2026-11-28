"""Summarize saved progress for a single project."""

import argparse
import datetime
from collections import Counter
from pathlib import Path

from qualification import (
    database_arguments,
    decoded_rows,
    project_audit,
    project_database,
    write_json,
)

REQUESTS = """FROM cg2_semantic_requests q
    JOIN cg2_semantic_runs r ON r.id = q.run_id WHERE r.project_id = ?"""
OBSERVATIONS = """FROM cg2_semantic_observations o
    JOIN cg2_semantic_runs r ON r.id = o.run_id WHERE r.project_id = ?"""


def progress(args):
    project = args.project
    with project_database(args) as db:
        projections = [
            row["payload"]
            for row in decoded_rows(
                db,
                "SELECT payload FROM cg2_claim_projections WHERE project_id = ?",
                project,
            )
        ]
        relations = [
            row["payload"]
            for row in decoded_rows(
                db,
                "SELECT payload FROM cg2_claim_relations WHERE project_id = ?",
                project,
            )
        ]
        requests = list(
            db.execute(
                f"SELECT q.stage, q.state, count(*) {REQUESTS} GROUP BY q.stage, q.state",
                (project,),
            )
        )
        return {
            "at": datetime.datetime.now(datetime.UTC).isoformat(timespec="seconds"),
            "claims": sum(len(row["claims"]) for row in projections),
            "projections": Counter(row["status"] for row in projections),
            "vectors": db.execute(
                "SELECT count(*) FROM cg2_embeddings WHERE project_id = ? AND vector IS NOT NULL",
                (project,),
            ).fetchone()[0],
            "requests": [list(row) for row in requests],
            "observations": db.execute(
                f"SELECT count(*) {OBSERVATIONS}", (project,)
            ).fetchone()[0],
            "relations": Counter(
                row["status"] + ":" + row["reason"] for row in relations
            ),
            "reasons": Counter(row["reason"] for row in relations),
            "audit": Counter(
                row["operation"] + ":" + row["event"]["state"]
                for row in project_audit(args)
            ),
            "jobs": [
                list(row)
                for row in db.execute(
                    "SELECT state, count(*) FROM cg2_evolution_jobs WHERE project_id = ? GROUP BY state",
                    (project,),
                )
            ],
            "dirty": db.execute(
                """SELECT count(*) FROM cg2_evolution_sources
                WHERE project_id = ? AND generation > consumed""",
                (project,),
            ).fetchone()[0],
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    database_arguments(parser)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    write_json(args.output_dir, "pulse.json", progress(args))


if __name__ == "__main__":
    main()
