"""Export saved graph evidence for one explicitly selected project."""

import argparse
import sqlite3
from pathlib import Path

from qualification import (
    database_arguments,
    decoded_rows,
    project_audit,
    project_database,
    write_json,
)

# Explicit columns keep later schema additions out of the export. Tables
# without their own project column inherit it from their authoritative parent.
QUERIES = {
    "sources": """SELECT id, title, body, current_revision_id
        FROM knowledge_objects WHERE project_id = ?""",
    "embeddings": """SELECT project_id, object_id, claim_id, revision_id, generation,
        space, input_hash, dimensions, template, failure, length(vector) AS vector_bytes
        FROM cg2_embeddings WHERE project_id = ?""",
    "cg2_claim_projections": """SELECT project_id, object_id, revision_id, fingerprint, extractor, payload
        FROM cg2_claim_projections WHERE project_id = ?""",
    "cg2_semantic_runs": """SELECT id, project_id, manifest, reserved, tokens, requests
        FROM cg2_semantic_runs WHERE project_id = ?""",
    "cg2_semantic_requests": """SELECT q.id, q.run_id, q.stage, q.state, q.candidates,
        q.permission_generation, q.reservation, q.token_reservation, q.accounting, q.attempt
        FROM cg2_semantic_requests q JOIN cg2_semantic_runs r ON r.id = q.run_id WHERE r.project_id = ?""",
    "cg2_semantic_observations": """SELECT o.run_id, o.candidate_id, o.payload
        FROM cg2_semantic_observations o JOIN cg2_semantic_runs r ON r.id = o.run_id WHERE r.project_id = ?""",
    "cg2_verification_attempts": """SELECT v.id, v.run_id, v.candidate_id, v.provider,
        v.state, v.reserved_cost, v.reserved_tokens, v.payload, v.accounting
        FROM cg2_verification_attempts v JOIN cg2_semantic_runs r ON r.id = v.run_id WHERE r.project_id = ?""",
    "cg2_claim_relations": """SELECT id, project_id, object_low, object_high, version, payload
        FROM cg2_claim_relations WHERE project_id = ?""",
    "cg2_relation_history": """SELECT h.relation_id, h.version, h.payload
        FROM cg2_relation_history h JOIN cg2_claim_relations r ON r.id = h.relation_id WHERE r.project_id = ?""",
    "cg2_evolution_jobs": """SELECT id, project_id, object_id, source_generation,
        project_generation, state, attempt, due, snapshot, plan, diagnostic
        FROM cg2_evolution_jobs WHERE project_id = ?""",
    "cg2_evolution_attempts": """SELECT a.job_id, a.attempt, a.state, a.diagnostic
        FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id = a.job_id WHERE j.project_id = ?""",
    "cg2_discovery_deltas": """SELECT project_id, object_id, frontier, source_generation, version
        FROM cg2_discovery_deltas WHERE project_id = ?""",
    "cg2_evolution_sources": """SELECT project_id, object_id, generation, consumed, cause, previous
        FROM cg2_evolution_sources WHERE project_id = ?""",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    database_arguments(parser)
    parser.add_argument(
        "--output-dir",
        required=True,
        type=Path,
        help="A new directory for the project snapshot",
    )
    parser.add_argument(
        "--include-source-evidence",
        required=True,
        action="store_true",
        help="Acknowledge that the selected project's text and graph evidence will be exported",
    )
    args = parser.parse_args()
    try:
        with project_database(args) as db:
            snapshot = {
                name: list(decoded_rows(db, query, args.project))
                for name, query in QUERIES.items()
            }
        snapshot["audit"] = project_audit(args)
        args.output_dir.mkdir(mode=0o700, parents=True, exist_ok=False)
        for name, payload in snapshot.items():
            write_json(args.output_dir, f"{name}.json", payload)
        write_json(args.output_dir, "project.json", {"project_id": args.project})
    except (OSError, ValueError, KeyError, sqlite3.Error) as error:
        # JSON and SQLite exceptions can include input data. Expose only a category.
        parser.exit(
            1,
            f"Export failed ({type(error).__name__}). Check the inputs and use a new output directory.\n",
        )


if __name__ == "__main__":
    main()
