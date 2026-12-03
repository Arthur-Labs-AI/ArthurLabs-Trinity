#!/usr/bin/env python3
"""CGv2.5 qualification semantic evaluation (read-only).

References are the single-assistant source review (not human gold). Drex and
Muse agreement is never treated as ground truth. Each reference idea pair is
classified by outcome; misses are attributed to the stage that lost them.

Usage: python3 -I cg25_semantics.py <arthur.db> <project> <reference-dispositions.json>
           <playground.tsv> <grounded-source-audit.json> <out.json>
"""
import collections, csv, json, sqlite3, sys

db, project, refs_path, tsv, grounded_path, out = sys.argv[1:7]
c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
q = lambda sql, *a: c.execute(sql, a).fetchall()
rows = list(csv.reader(open(tsv), delimiter="\t"))
title_of_index = {str(i): r[2] for i, r in enumerate(rows[1:], 1)}
objects = {t: o for o, t in q("SELECT id, title FROM knowledge_objects WHERE project_id=?", project)}
title = {o: t for t, o in objects.items()}

relations = collections.defaultdict(list)
for tier, kind, direction, payload in q("SELECT tier, kind, direction, payload FROM cg25_relations WHERE project_id=?", project):
    p = json.loads(payload)["proposal"]
    a = json.loads(payload).get("agreement") or {}
    relations[frozenset((p["source"]["object"], p["target"]["object"]))].append({
        "tier": tier, "kind": kind, "symmetric": direction == "symmetric",
        "source": title[p["source"]["object"]], "target": title[p["target"]["object"]],
        "source_quotes": [s["quote"] for s in p["source_spans"]], "target_quotes": [s["quote"] for s in p["target_spans"]],
        "subject": p["subject"], "action": p["action"], "scope": p["scope"], "conditions": p["conditions"],
        "uncertainty": p["uncertainty"], "competing": [p["competing_kind"], p["competing_why"]],
        "drex": "agrees" if a.get("drex_agrees") else "silent" if a.get("drex_silent") else "disagrees",
        "drex_disagrees": a.get("drex_disagrees"), "held_by": a.get("held_by"),
    })

planned = {o for (o,) in q("SELECT DISTINCT object_id FROM cg2_evolution_jobs WHERE project_id=? AND plan IS NOT NULL", project)}
obs = collections.defaultdict(list)
for (payload,) in q("SELECT o.payload FROM cg2_semantic_observations o JOIN cg2_semantic_runs r ON r.id=o.run_id WHERE r.project_id=?", project):
    o = json.loads(payload)
    key = frozenset((o["input"]["a"]["snapshot"]["key"]["object"], o["input"]["b"]["snapshot"]["key"]["object"]))
    route = o.get("route") or {}
    eff = ((o.get("effective") or {}).get("judgement") or {}).get("verdict")
    obs[key].append({
        "s1": bool(o.get("one")),
        "closed": bool(o.get("one")) and not (route.get("reasons") or []) and not (route.get("sample") or {}).get("sampled"),
    })
reasoner = {}
for focus, partners_json, response in q("SELECT focus_object, partners, response FROM cg25_reasoner_requests WHERE project_id=?", project):
    o = ((json.loads(response) or {}).get("outcome") if response else None) or {}
    for p in json.loads(partners_json):
        key = frozenset((focus, p["object"]))
        verdict = ("unrelated" if p["object"] in o.get("unrelated", []) else
                   "unresolved" if p["object"] in o.get("unresolved", []) else
                   "proposed" if any({pr["source"]["object"], pr["target"]["object"]} == set(key) for pr in o.get("proposals", [])) else
                   "rejected" if any(r.get("partner") == p["object"] for r in o.get("rejections", [])) else
                   "no_answer")
        reasoner.setdefault(key, []).append(verdict)


def evaluate(a_title, b_title, kind, direction_ab):
    a, b = objects[a_title], objects[b_title]
    key = frozenset((a, b))
    found = [r for r in relations[key] if r["tier"] not in ("stale", "rejected")]
    if kind == "no_relation":
        outcome = "false_positive" if found else "correct_negative"
    else:
        def matches(r):
            if r["kind"] != kind:
                return False
            if kind in ("duplicates", "contradicts"):
                return True
            src, dst = (a_title, b_title) if direction_ab else (b_title, a_title)
            return (r["source"], r["target"]) == (src, dst)
        exact = [r for r in found if matches(r)]
        if exact:
            outcome = "exact_kind_direction"
        elif found:
            outcome = "relation_other_kind_or_direction"
        elif a not in planned and b not in planned:
            outcome = "missed:source_never_planned"
        elif key not in obs:
            outcome = "missed:retrieval_not_nominated"
        elif key not in reasoner and all(o["closed"] or not o["s1"] for o in obs[key]):
            outcome = "missed:negative_routing" if any(o["s1"] for o in obs[key]) else "missed:s1_pending"
        elif key in reasoner and "rejected" in reasoner[key]:
            outcome = "missed:native_validation"
        elif key in reasoner:
            outcome = "missed:reasoner_" + "_".join(sorted(set(reasoner[key])))
        else:
            outcome = "missed:escalated_not_reasoned"
    return outcome, found, {"claim_pairs": len(obs.get(key, [])), "closed": sum(o["closed"] for o in obs.get(key, [])),
                            "reasoner": reasoner.get(key), "planned": [a in planned, b in planned]}


cases = []
for ref in json.load(open(refs_path)):
    a = title_of_index[ref["a"].split(".")[0]]
    b = title_of_index[ref["b"].split(".")[0]]
    outcome, found, trace = evaluate(a, b, ref["kind"], ref["direction"] != "b_to_a")
    cases.append({"id": ref["id"], "status": ref["status"], "expected": f"{ref['kind']} {ref['direction']} {a} -> {b}",
                  "outcome": outcome, "found": found, "trace": trace})
grounded = []
for g in json.load(open(grounded_path)):
    a, b = g["sides"]["a"]["source"]["title"], g["sides"]["b"]["source"]["title"]
    outcome, found, trace = evaluate(a, b, g["kind"], g["direction"] != "b_to_a")
    grounded.append({"case": g["case"], "historical": f"{g['kind']} {g['direction']} {a} -> {b}",
                     "assessment": g["semantic_assessment"], "now": [(r["tier"], r["kind"], r["source"], r["target"], r["drex"]) for r in found],
                     "outcome_vs_historical_kind": outcome, "found": found})
summary = collections.Counter(f"{c['status']}:{c['outcome']}" for c in cases)
agreed = [dict(r, pair=sorted([r["source"], r["target"]])) for rs in relations.values() for r in rs if r["tier"] == "agreed"]
high_possible = [r for rs in relations.values() for r in rs if r["tier"] == "possible" and r["kind"] in ("contradicts", "supersedes", "depends_on")]
report = {"label": "CGv2.5 qualification vs single-assistant source review (provisional, not human gold)",
          "summary": dict(sorted(summary.items())), "cases": cases, "grounded_historical": grounded,
          "agreed": agreed, "high_impact_possible": high_possible,
          "sources_planned": len(planned)}
json.dump(report, open(out, "w"), indent=2, ensure_ascii=False)
for k, v in sorted(summary.items()):
    print(f"{v:3d} {k}")
for g in grounded:
    print(g["case"], g["assessment"], g["historical"][:60], "->", g["now"])
