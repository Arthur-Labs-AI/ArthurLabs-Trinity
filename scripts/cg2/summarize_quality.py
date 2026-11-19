#!/usr/bin/env python3
"""Read only the local benchmark journal. Never initializes a provider."""
from collections import defaultdict
import csv
import hashlib
import json
from pathlib import Path
import sys

def read_events(path):
    with path.open() as stream:
        # A process interruption can leave a final incomplete record; all previous
        # records were synced independently. Invalid complete lines are errors.
        for line in stream:
            if line.endswith("\n"):
                yield json.loads(line)


def rate(numerator, denominator):
    return numerator / denominator if denominator else None


def is_positive(label):
    return isinstance(label, dict) and "kind" in label


def score(rows, field, exact_direction, extra=0):
    positives = sum(is_positive(row["gold"]) for row in rows)
    predictions = sum(is_positive(row[field]) for row in rows) + extra
    correct = sum(
        is_positive(row["gold"]) and is_positive(row[field])
        and (
            row["gold"] == row[field] if exact_direction
            else row["gold"]["kind"] == row[field]["kind"]
        )
        for row in rows
    )
    return {
        "tp": correct, "fp": predictions - correct, "fn": positives - correct,
        "precision": rate(correct, predictions), "recall": rate(correct, positives),
        "f1": rate(2 * correct, predictions + positives),
    }


def analyze_development(path, events):
    started, = [e for e in events if e.get("state") == "started"]
    paired = {e["case"] for e in events if e.get("state") == "paired_scenario_complete"}
    completed = [e for e in events if e.get("state") == "finished"]
    rows = defaultdict(list)
    decisions = {}
    costs = defaultdict(lambda: defaultdict(int))
    arm_cost = defaultdict(int)
    paired_arm_cost = defaultdict(int)
    extras = defaultdict(int)
    records = {}
    held = {}
    denied = []
    grades = defaultdict(int)
    all_grades = defaultdict(int)
    for e in events:
        stage = e.get("stage")
        arm = e.get("arm")
        case = e.get("case")
        if stage == "pair_results" and case in paired:
            rows[arm].extend(e["rows"])
            extras[arm] += e["extra_verified"]
        elif stage == "candidate_decision" and e["slots"] is not None:
            decisions[(arm, case, *e["slots"])] = e
        elif stage == "extraction_grade":
            for bucket in [all_grades] + ([grades] if case in paired else []):
                bucket["sources"] += 1
                bucket["expected_claims"] += e["expected_claims"]
                bucket["malformed"] += int(e["malformed"])
                for key, count in (e["grade"] or {}).items():
                    if isinstance(count, int) and key != "expected_claims":
                        bucket[key] += count

    budget = started["authorized_ceiling_microusd"]
    total = 0
    for e in read_events(path.with_name("spend.jsonl")):
        state = e["state"]
        if state == "reserved":
            assert not held and total == e["settled_before_microusd"]
            assert total + e["reserved_microusd"] <= budget
            held[e["number"]] = e
        elif state == "denied":
            denied.append(e)
        else:
            ticket = held[e["number"]]
            group = costs[(ticket["provider"], ticket["stage"])]
            group["requests"] += 1
            group["reported_input_tokens"] += e["input_tokens"] or 0
            group["reported_output_tokens"] += e["output_tokens"] or 0
            records[e["number"]] = {"reservation": ticket, "completion": e}
            if state == "reconciled":
                settled = e["estimated_microusd"]
                total += settled
                group["estimated_microusd"] += settled
                arm = ticket["arm"] or "shared"
                arm_cost[arm] += settled
                if ticket["case"] in paired:
                    paired_arm_cost[arm] += settled
                del held[e["number"]]
            else:
                group["unknown_or_overrun_requests"] += 1
                group["unreconciled_reported_estimate_microusd"] += e["estimated_microusd"] or 0

    corpus = Path(__file__).resolve().parents[2] / "docs/architecture/cognitive-graph-v2/quality/development.tsv"
    assert hashlib.sha256(corpus.read_bytes()).hexdigest() == started["dataset_sha256"]
    with corpus.open() as stream:
        sources = {case["id"]: case for case in csv.DictReader(stream, delimiter="\t")}
    scores = {e["arm"]: e["metrics"] for e in events if e.get("state") == "scored"}
    errors = []
    overrides = []
    for arm in "ABCD":
        arm_rows = rows[arm]
        metrics = scores.setdefault(arm, {})
        metrics["proposal_exact_kind"] = score(arm_rows, "predicted", False)
        metrics["proposal_exact_kind_and_direction"] = score(arm_rows, "predicted", True)
        verified = score(arm_rows, "persisted", True, extras[arm])
        metrics["verified_exact"] = verified
        comparable_spend = paired_arm_cost[arm] + paired_arm_cost["shared"]
        metrics["paired_arms_standalone_cost_microusd"] = comparable_spend
        metrics["microusd_per_correct_verified"] = rate(comparable_spend, verified["tp"])
        for row in arm_rows:
            case = sources[row["case"]]
            error = row["predicted"] != row["gold"] or (
                is_positive(row["gold"]) and row["persisted"] != row["gold"]
            ) or (row["persisted"] is not None and row["persisted"] != row["gold"])
            changed = row["s1"] is not None and row["s2"] is not None and row["s1"] != row["s2"]
            if error or changed:
                detail = {
                    "arm": arm, **row,
                    "source_a": case["a"].split(" ¶ ")[row["a"]],
                    "source_b": case["b"].split(" ¶ ")[row["b"]],
                    "draft_reference_rationale": case["rationale"] if row["a"] == row["b"] == 0 else None,
                    "model_and_verification": decisions.get((arm,row["case"],row["a"],row["b"])),
                }
                if error:
                    errors.append(detail)
                if changed:
                    overrides.append({
                        **detail, "applied": row["predicted"] == row["s2"],
                        "correction": row["s2"] == row["gold"],
                        "introduced_error": row["s1"] == row["gold"],
                    })

    return {
        "status": completed[-1] if completed else {"state":"interrupted"},
        "setup": started, "paired_scenarios": sorted(paired),
        "paired_claim_pairs": len(rows["A"]),
        "scheduled_pairs_by_arm": {arm: sum(row["scheduled"] for row in rows[arm]) for arm in "ABCD"},
        "usage_by_provider_stage": {f"{provider}/{stage}": usage for (provider, stage), usage in costs.items()},
        "estimated_total_microusd": total, "unsettled": list(held.values()), "denied": denied,
        "completion_failures": [entry for entry in records.values() if entry["completion"]["failure"]],
        "estimated_cost_microusd_by_arm_excluding_shared": arm_cost,
        "extraction_paired": grades, "extraction_all_started": all_grades,
        "scores_provisional": scores, "individual_errors": errors, "system_two_label_changes": overrides,
        "invoice": "NOT_MEASURED",
    }


def analyze_legacy(events):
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
    return result

def main():
    path = Path(sys.argv[1])
    events = list(read_events(path))
    if any(e.get("state") == "started" for e in events):
        result = analyze_development(path, events)
    else:
        result = analyze_legacy(events)
    print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
