#!/usr/bin/env python3
"""Scores the CGv2.5 semantic remediation campaign by the predeclared criteria
(PREDECLARATION.md). Read-only over campaign outputs.

Usage: python3 -I score.py <eval-cases.json> <batch-groups.json> <campaign dir> <out.json>
"""
import collections, json, statistics, sys

cases_path, groups_path, cdir, out = sys.argv[1:5]
cases = {c["id"]: c for c in json.load(open(cases_path))["cases"]}
UNSCORED = {"EC2", "R16", "G07", "R19", "R17"}  # owner adjudication (predeclared)
rows = [json.loads(l) for l in open(f"{cdir}/reasoner-results.jsonl")]


def rels(row, focus_suffix="#F"):
    o = row.get("outcome") or {}
    found = []
    for p in o.get("proposals", []):
        if p["symmetric"]:
            d = "symmetric"
        else:
            d = "focus_to_partner" if p["source"]["object"].endswith(focus_suffix) else "partner_to_focus"
        found.append({"kind": p["kind"], "dir": d, "target_quotes": [s["quote"] for s in p["target_spans"]],
                      "source_quotes": [s["quote"] for s in p["source_spans"]], "uncertainty": p["uncertainty"],
                      "source_status": p.get("source_status"), "target_status": p.get("target_status"),
                      "competing": [p.get("competing_kind"), p.get("competing_why")]})
    return found, o.get("rejections", []), o.get("unrelated", []), o.get("unresolved", [])


def judge(case, found):
    accept = {tuple(a) for a in case["accept"]}
    forbid = set(case["forbid"])
    pairs = {(f["kind"], f["dir"]) for f in found}
    cite = case.get("must_cite") or {}
    if case["group"] == "negative_control":
        fp = cite.get("forbid_pair")
        if fp:
            bad = [f for f in found if any(fp[0] in q or q in fp[0] for q in f["source_quotes"] + f["target_quotes"])
                   and any(fp[1] in q or q in fp[1] for q in f["source_quotes"] + f["target_quotes"])]
            return "false_positive" if bad else "correct", None
        return ("false_positive" if found else "correct"), None
    if any(f["kind"] in forbid for f in found):
        return "false_positive", None
    if not accept:
        return ("false_positive" if found else "correct"), None
    if pairs & accept:
        evidence = None
        need = cite.get("target_must_include")
        if need:
            ok = [f for f in found if (f["kind"], f["dir"]) in accept and any(need in q for q in f["target_quotes"])]
            evidence = bool(ok)
        return "correct", evidence
    return ("wrong_kind_or_direction" if found else "missed"), None


report = {"primary": {}, "per_case": {}, "context_pairs": {}, "stability": {}, "batching": {}, "performance": {}, "multi": {}}
by = collections.defaultdict(dict)
for r in rows:
    if r["phase"] in ("primary", "stability"):
        by[(r["cases"][0], r["contract"])][r["phase"]] = r
for contract in ("v1", "v2"):
    tally = collections.Counter(); groups = collections.defaultdict(collections.Counter); evid = collections.Counter(); rejections = collections.Counter()
    for cid, case in cases.items():
        row = by[(cid, contract)].get("primary")
        if row is None or row["state"] != "ok" or row.get("outcome") is None:
            verdict, evidence = "request_failed", None
            found, rej = [], []
        else:
            found, rej, _, _ = rels(row)
            verdict, evidence = judge(case, found)
        for x in rej:
            rejections[x["reason"]] += 1
        rec = report["per_case"].setdefault(cid, {"group": case["group"], "lang": case.get("lang"), "accept": case["accept"], "forbid": case["forbid"]})
        rec[contract] = {"verdict": verdict, "found": [(f["kind"], f["dir"]) for f in found], "evidence_ok": evidence,
                         "rejections": [x["reason"] for x in rej],
                         "statuses": [(f["source_status"], f["target_status"]) for f in found]}
        if cid in UNSCORED:
            continue
        tally[verdict] += 1
        groups[case["group"]][verdict] += 1
        if evidence is not None:
            evid["ok" if evidence else "wrong_endpoint"] += 1
    report["primary"][contract] = {"scored_cases": sum(tally.values()), "tally": dict(tally),
                                   "by_group": {g: dict(c) for g, c in groups.items()}, "evidence": dict(evid),
                                   "validation_rejections": dict(rejections)}
# context pairs
pairs = collections.defaultdict(list)
for cid, case in cases.items():
    if case["group"] == "context":
        pairs[cid.split("-")[0]].append(cid)
for contract in ("v1", "v2"):
    both = 0; detail = {}
    for p, ids in sorted(pairs.items()):
        vs = {i: report["per_case"][i][contract]["verdict"] for i in ids}
        detail[p] = vs
        both += all(v == "correct" for v in vs.values())
    report["context_pairs"][contract] = {"pairs_fully_correct": both, "pairs": len(pairs), "detail": detail}
# stability
for contract in ("v1", "v2"):
    same = n = 0
    for cid, case in cases.items():
        if case["group"] != "context":
            continue
        a, b = by[(cid, contract)].get("primary"), by[(cid, contract)].get("stability")
        if not a or not b:
            continue
        fa = sorted((f["kind"], f["dir"]) for f in rels(a)[0]); fb = sorted((f["kind"], f["dir"]) for f in rels(b)[0])
        n += 1; same += fa == fb
    report["stability"][contract] = {"identical_relation_sets": same, "compared": n}
# multi-relation
for contract in ("v1", "v2"):
    report["multi"][contract] = {cid: [(f["kind"], f["dir"]) for f in rels(by[(cid, contract)]["primary"])[0]]
                                 for cid, c in cases.items() if c["group"] == "multi" and by[(cid, contract)].get("primary")}
# batching: per partner relations across batch sizes
groups = {g["id"]: g for g in json.load(open(groups_path))["groups"]}
for contract in ("v1", "v2"):
    out_g = {}
    for gid, g in groups.items():
        per = collections.defaultdict(dict)
        for r in rows:
            if r["phase"] != "batching" or r["contract"] != contract or not r["label"].startswith(gid + "|"):
                continue
            o = r.get("outcome") or {}
            for pid in r["partners"]:
                rs = [(p["kind"], "symmetric" if p["symmetric"] else ("focus_to_partner" if p["source"]["object"].endswith("#F") else "partner_to_focus"))
                      for p in o.get("proposals", []) if pid in (p["source"]["object"], p["target"]["object"])]
                per[pid][r["batch"]] = {"relations": sorted(rs), "unrelated": pid in o.get("unrelated", []),
                                        "unresolved": pid in o.get("unresolved", []), "state": r["state"]}
        out_g[gid] = {g["partners"][int(pid.split("#P")[1])]["title"]: v for pid, v in per.items()}
    report["batching"][contract] = out_g
# batching summary
for contract in ("v1", "v2"):
    agree = changed = lost = gained = 0
    for g in report["batching"][contract].values():
        for partner, sizes in g.items():
            r1, r4 = sizes.get(1, {}).get("relations"), sizes.get(4, {}).get("relations")
            if r1 is None or r4 is None:
                continue
            if r1 == r4: agree += 1
            else:
                changed += 1
                lost += len(set(r1) - set(r4)); gained += len(set(r4) - set(r1))
    report["batching"][contract + "_summary_b1_vs_b4"] = {"same": agree, "different": changed, "relations_only_in_b1": lost, "relations_only_in_b4": gained}
# performance
def perf(sel):
    xs = [r for r in rows if sel(r) and r["state"] == "ok"]
    if not xs:
        return None
    lat = [r["latency_s"] for r in xs]; inp = [r["input_tokens"] or 0 for r in xs]; outp = [r["output_tokens"] or 0 for r in xs]
    return {"requests": len(xs), "latency_p50": round(statistics.median(lat), 2), "latency_mean": round(statistics.mean(lat), 2),
            "input_mean": round(statistics.mean(inp)), "output_mean": round(statistics.mean(outp)),
            "failed": sum(1 for r in rows if sel(r) and r["state"] != "ok")}
for contract in ("v1", "v2"):
    report["performance"][contract + "_single"] = perf(lambda r, c=contract: r["contract"] == c and r["phase"] in ("primary", "stability"))
    for b in (1, 2, 4):
        report["performance"][f"{contract}_batch{b}"] = perf(lambda r, c=contract, b=b: r["contract"] == c and r["phase"] == "batching" and r["batch"] == b)
# targeted Drex
try:
    d = json.load(open(f"{cdir}/drex-targeted.json"))
    v2rel = {}
    for cid in cases:
        row = by[(cid, "v2")].get("primary")
        if row:
            for p in (row.get("outcome") or {}).get("proposals", []):
                v2rel[f"{row['label']}|{p['source']['object']}->{p['target']['object']}"] = (cid, p["kind"], p["symmetric"])
    comp = collections.Counter(); by_verdict = collections.Counter()
    for res in d["results"]:
        for lab in res["labels"]:
            if "key" not in lab:
                comp["request_failed"] += 1; continue
            cid, kind, sym = v2rel.get(lab["key"], (None, None, None))
            l = lab["label"] or "none"
            k = l.split("/")[0].lower()
            ok = k.replace("dependson", "depends_on").replace("derivedfrom", "derived_from") == kind and (sym or l.endswith("AToB") or l.endswith("Symmetric"))
            comp["compatible" if ok else ("no_relation" if l == "no_relation" else "other")] += 1
            if cid and cid not in UNSCORED:
                by_verdict[(report["per_case"][cid]["v2"]["verdict"], "compatible" if ok else "not")] += 1
    report["targeted_drex"] = {"pairs": d["pairs"], "requests": d["requests"], "wall_s": d["wall_s"],
                               "votes": dict(comp), "by_case_verdict": {f"{a}|{b}": v for (a, b), v in by_verdict.items()},
                               "latency": [r["latency_s"] for r in d["results"]]}
except FileNotFoundError:
    report["targeted_drex"] = None
report["meter"] = json.load(open(f"{cdir}/meter.json")) if __import__("os").path.exists(f"{cdir}/meter.json") else None
json.dump(report, open(out, "w"), indent=1, ensure_ascii=False)
for c in ("v1", "v2"):
    print(c, report["primary"][c]["tally"], "evidence", report["primary"][c]["evidence"], "rejections", report["primary"][c]["validation_rejections"])
    print("   context pairs fully correct", report["context_pairs"][c]["pairs_fully_correct"], "/", report["context_pairs"][c]["pairs"], "| stability", report["stability"][c])
    print("   by group", report["primary"][c]["by_group"])
    print("   batching", report["batching"][c + "_summary_b1_vs_b4"])
    print("   perf", report["performance"][c + "_single"], report["performance"][f"{c}_batch4"], report["performance"][f"{c}_batch1"])
print("targeted drex", json.dumps(report["targeted_drex"])[:600] if report["targeted_drex"] else None)
