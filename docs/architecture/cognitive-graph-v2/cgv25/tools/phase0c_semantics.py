#!/usr/bin/env python3
"""Phase 0c semantic and routing comparison against retained reference cases.

Read-only. Reference cases are the single-assistant source review from the
semantic audit (not a human-adjudicated benchmark); Muse agreement is never
treated as ground truth.

Usage: python3 -I phase0c_semantics.py <arthur.db> <project-id> <reference-dispositions.json> <playground.tsv>
"""
import collections, csv, json, sqlite3, sys
from datetime import datetime

db, project, refs_path, tsv = sys.argv[1:5]
rows = list(csv.reader(open(tsv), delimiter="\t"))
titles = {str(i): r[2] for i, r in enumerate(rows[1:], 1)}
refs = json.load(open(refs_path))
c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
relations = [json.loads(p) for (p,) in c.execute("SELECT payload FROM cg2_claim_relations WHERE project_id=?", (project,))]


def ends(observation, direction):
    a = observation["input"]["a"]["snapshot"]["title"]
    b = observation["input"]["b"]["snapshot"]["title"]
    return (b, a) if direction == "b_to_a" else (a, b)


by_pair = collections.defaultdict(list)
for r in relations:
    src, dst = ends(r["observation"], r["direction"])
    by_pair[frozenset((src, dst))].append({
        "kind": r["kind"], "direction": r["direction"], "source": src, "target": dst,
        "status": r["status"], "reason": r["reason"], "created_at": r.get("created_at"),
    })

# Every observation, to see whether a reference idea pair was nominated and how it routed.
obs_by_pair = collections.defaultdict(list)
for (payload,) in c.execute("SELECT o.payload FROM cg2_semantic_observations o JOIN cg2_semantic_runs r ON r.id=o.run_id WHERE r.project_id=?", (project,)):
    o = json.loads(payload)
    a = o["input"]["a"]["snapshot"]["title"]
    b = o["input"]["b"]["snapshot"]["title"]
    route = o.get("route") or {}
    one = ((o.get("one") or {}).get("judgement") or {}).get("verdict") or {}
    two = ((o.get("two") or {}).get("judgement") or {}).get("verdict") or {}
    scores = (o.get("one") or {}).get("drex_scores") or {}
    obs_by_pair[frozenset((a, b))].append({
        "closed_by_gate": bool(o.get("one")) and not route.get("reasons"),
        "sampled": (route.get("sample") or {}).get("sampled", False),
        "reasons": route.get("reasons"),
        "s1": (one.get("detail") or {}).get("kind") or (one.get("detail") or {}).get("outcome"),
        "s2": (two.get("detail") or {}).get("kind") or (two.get("detail") or {}).get("outcome"),
        "p_no_relation": (scores.get("probabilities") or {}).get("no_relation"),
    })

results = []
for ref in refs:
    a = titles[ref["a"].split(".")[0]]
    b = titles[ref["b"].split(".")[0]]
    key = frozenset((a, b))
    found = by_pair.get(key, [])
    observed = obs_by_pair.get(key, [])
    expected_kind = ref["kind"]
    if expected_kind == "no_relation":
        outcome = "false_positive" if found else "correct_negative"
    else:
        exact = [f for f in found if f["kind"] == expected_kind and (
            expected_kind in ("duplicates", "contradicts") or (f["source"], f["target"]) == (a, b))]
        outcome = ("exact_kind_direction" if exact else "relation_other_kind_or_direction" if found
                   else "nominated_not_related" if observed else "not_nominated")
    gate_closed_s1_positive_free = [o for o in observed if o["closed_by_gate"]]
    results.append({
        "id": ref["id"], "status": ref["status"], "expected": f"{expected_kind} {a} -> {b}",
        "outcome": outcome, "found": found, "claim_pairs_nominated": len(observed),
        "claim_pairs_closed_by_gate": len(gate_closed_s1_positive_free),
        "claim_pairs_escalated": sum(1 for o in observed if not o["closed_by_gate"]),
        "grounded": any(f["reason"] == "grounded" for f in found),
    })

summary = collections.Counter((r["status"], r["outcome"]) for r in results)
# A reference idea pair is "missed by selective routing" only if it was nominated,
# every one of its claim pairs was closed by the gate, and no relation exists.
missed_by_routing = [r["id"] for r in results if r["status"] != "negative_control"
                     and r["claim_pairs_nominated"] and r["claim_pairs_escalated"] == 0 and not r["found"]]
times = sorted(r["created_at"] for r in relations if r.get("created_at"))
print(json.dumps({
    "label": "comparison against single-assistant source review (provisional, not human gold)",
    "relations": len(relations),
    "first_relation_created_at": times[0] if times else None,
    "summary": {f"{k[0]}:{k[1]}": v for k, v in sorted(summary.items())},
    "missed_by_selective_routing": missed_by_routing,
    "grounded_reference_cases": [r["id"] for r in results if r["grounded"]],
    "cases": results,
}, indent=2, ensure_ascii=False))
