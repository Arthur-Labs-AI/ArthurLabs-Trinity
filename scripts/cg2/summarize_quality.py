#!/usr/bin/env python3
"""Read only the local benchmark journal. Never initializes a provider."""
from collections import defaultdict
import json
from pathlib import Path
import sys

events = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
reservation, = [row for row in events if row.get("state") == "reserved_full_schedule"]
costs = defaultdict(lambda: [0, 0, 0])
scores = {}
pair_results = defaultdict(list)
extraction_matches = defaultdict(int)
for event in events:
    stage = event.get("stage")
    arm = event.get("arm", "shared")
    if stage == "extraction" and "estimated_microusd" in event:
        costs["shared"][0] += event.get("input_tokens") or 0
        costs["shared"][1] += event.get("output_tokens") or 0
        costs["shared"][2] += event["estimated_microusd"]
    elif stage == "embedding" and "report" in event:
        costs["shared"][0] += event["report"]["reported_tokens"]
        costs["shared"][2] += event["report"].get("cost_microusd") or 0
    elif stage == "classified":
        for item in event["accounting"]:
            costs[arm][0] += item.get("input_tokens") or 0
            costs[arm][1] += item.get("output_tokens") or 0
            costs[arm][2] += item["charged_microusd"]
    elif stage == "verification":
        for item in event["attempts"]:
            usage = item.get("usage") or {}
            costs[arm][0] += usage.get("input_tokens") or 0
            costs[arm][1] += usage.get("output_tokens") or 0
            costs[arm][2] += usage.get("cost_microusd", item["reserved_cost"])
    elif stage == "pair_results":
        pair_results[arm].extend(event["rows"])
    elif stage == "extraction_grade":
        extraction_matches["sources"] += 1
        if event["grade"] is None:
            extraction_matches["malformed"] += 1
        else:
            for key, count in event["grade"].items():
                if isinstance(count, int):
                    extraction_matches[key] += count
    if event.get("state") == "scored":
        scores[arm] = event["metrics"]

result = {
    "status": "complete" if len(scores) == 4 else "interrupted_costs_visible_in_journal_only",
    "budget": reservation,
    "usage_columns": ["reported_input_tokens", "reported_output_tokens", "estimated_or_reserved_microusd"],
    "usage": costs,
    "journal_total_microusd": sum(values[2] for values in costs.values()),
    "per_arm_if_run_alone_microusd": {arm: costs[arm][2] + costs["shared"][2] for arm in scores},
    "extraction": extraction_matches,
    "metrics": scores,
    "audit_exact_recovery_pairs": [
        {"case": row["case"], "a": row["a"], "b": row["b"], "audit": row["audit"]}
        for row in pair_results["D"] if row["exact_recovery"]
    ],
    "invoice": "NOT_MEASURED"
}
print(json.dumps(result, indent=2, ensure_ascii=False))
