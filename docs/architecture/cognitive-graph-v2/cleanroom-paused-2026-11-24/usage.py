"""Summarize project-scoped usage recorded during saved analysis."""

import argparse
from collections import Counter
from pathlib import Path

from qualification import (
    database_arguments,
    decoded_rows,
    number,
    project_audit,
    project_database,
    write_json,
)


def summarize(args):
    operations = {}
    audit = project_audit(args)
    for operation in sorted({row["operation"] for row in audit}):
        events = [row["event"] for row in audit if row["operation"] == operation]
        usage = [event["usage"] for event in events if event["state"] == "response"]
        operations[operation] = {
            "dispatches": sum(event["state"] == "dispatch" for event in events),
            "responses": len(usage),
            "input_tokens": sum(row["input_tokens"] for row in usage),
            "output_tokens": sum(row["output_tokens"] for row in usage),
            "reasoning_tokens_included_in_output": sum(
                row["output_tokens_details"]["reasoning_tokens"] for row in usage
            ),
            "reported_cash_cost": sum(row["cost"] for row in usage),
            "reported_go_allowance": sum(row["opencode"]["allowance"] for row in usage),
        }
    with project_database(args) as db:
        requests = [
            row["accounting"]
            for row in decoded_rows(
                db,
                """
            SELECT q.accounting FROM cg2_semantic_requests q
            JOIN cg2_semantic_runs r ON r.id = q.run_id
            WHERE r.project_id = ? AND q.stage = 'one' AND q.accounting IS NOT NULL
        """,
                args.project,
            )
        ]
        indexes = [
            row["diagnostic"].get("index")
            for row in decoded_rows(
                db,
                """
            SELECT a.diagnostic FROM cg2_evolution_attempts a
            JOIN cg2_evolution_jobs j ON j.id = a.job_id
            WHERE j.project_id = ? AND a.diagnostic IS NOT NULL
        """,
                args.project,
            )
        ]
    operations["drex"] = {
        "requests": len(requests),
        "input_tokens": sum(number(row, "input_tokens") for row in requests),
        "output_tokens": sum(number(row, "output_tokens") for row in requests),
        "configured_cost_microusd": sum(
            number(row, "charged_microusd") for row in requests
        ),
        "failures": Counter(row["failure"] for row in requests),
    }
    indexes = [row for row in indexes if row]
    tokens = sum(number(row, "reported_tokens") for row in indexes)
    operations["openai_embeddings"] = {
        "requests": sum(number(row, "requests") for row in indexes),
        "reported_tokens": tokens,
        "index_estimated_cost_microusd": sum(
            number(row, "cost_microusd") for row in indexes
        ),
        "reported_token_cost_at_configured_rate_usd": tokens * 0.02 / 1_000_000,
    }
    # The profile-wide ledger has no project key, so it cannot be attributed here.
    operations["provider_invoice_usd"] = None
    return operations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    database_arguments(parser)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    write_json(args.output_dir, "usage.json", summarize(args))


if __name__ == "__main__":
    main()
