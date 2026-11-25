#!/usr/bin/env python3
"""CGv2.5 Phase 1b offline retrieval comparison (read-only, no inference).

A = generative P1 claims (stored claim vectors) + object vectors
B = native segments (lexical, no new embeddings) + object vectors
C = hybrid A + B
Also: object-only and claim-only baselines, and citation fidelity of native
segments against the evidence quotes and P1 anchors that exist today.

Reference cases are the single-assistant source review (not human gold).

Usage: python3 -I phase1b_retrieval.py <arthur.db> <project> <segments.json> \
          <reference-dispositions.json> <playground.tsv> <out.json>
"""
import collections, csv, json, math, re, sqlite3, struct, sys

db, project, seg_path, refs_path, tsv, out_path = sys.argv[1:7]
c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
rows = list(csv.reader(open(tsv), delimiter="\t"))
title_of_index = {str(i): r[2] for i, r in enumerate(rows[1:], 1)}
segments = {s["object"]: s for s in json.load(open(seg_path)) if s["project"] == project}
objects = {oid: s["title"] for oid, s in segments.items()}
by_title = {t: o for o, t in objects.items()}


def unpack(blob):
    v = struct.unpack(f"<{len(blob) // 4}f", blob)
    n = math.sqrt(sum(x * x for x in v)) or 1.0
    return [x / n for x in v]


obj_vec, claim_vecs = {}, collections.defaultdict(list)
for oid, claim, blob in c.execute(
        "SELECT object_id, claim_id, vector FROM cg2_embeddings WHERE project_id=? AND vector IS NOT NULL", (project,)):
    if oid not in objects:
        continue
    (claim_vecs[oid].append(unpack(blob)) if claim else obj_vec.__setitem__(oid, unpack(blob)))

p1_claims = {}
for oid, payload in c.execute("SELECT object_id, payload FROM cg2_claim_projections WHERE project_id=?", (project,)):
    p1_claims[oid] = json.loads(payload)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


TOKEN = re.compile(r"\w+", re.UNICODE)
STOP = set("the and for with that this are from into each when will can its was were has have not but all any our "
           "their which who what how why also only than then them they so as of to in on is be by an or at a it "
           "за на се да от по че ще без при като кой как има или но и в с е са не".split())


def tokens(text):
    return {t for t in (w.lower() for w in TOKEN.findall(text)) if len(t) >= 3 and t not in STOP}


seg_tokens = {o: [tokens(s["text"]) | tokens(segments[o]["title"]) for s in segments[o]["segments"]] for o in objects}


def jaccard(a, b):
    return len(a & b) / len(a | b) if a and b else 0.0


ids = sorted(objects)
channels = {
    "object": lambda i, j: dot(obj_vec[i], obj_vec[j]) if i in obj_vec and j in obj_vec else -1,
    "p1_claims": lambda i, j: max((dot(a, b) for a in claim_vecs[i] for b in claim_vecs[j]), default=-1),
    "segment_lexical": lambda i, j: max((jaccard(a, b) for a in seg_tokens[i] for b in seg_tokens[j]), default=0),
}
score = {name: {(i, j): f(i, j) for i in ids for j in ids if i != j} for name, f in channels.items()}


def ranks(name):
    out = {}
    for i in ids:
        order = sorted((j for j in ids if j != i), key=lambda j: -score[name][(i, j)])
        out[i] = {j: r for r, j in enumerate(order, 1)}
    return out


rank = {name: ranks(name) for name in channels}


def fused(names):
    out = {}
    for i in ids:
        rrf = {j: sum(1.0 / (60 + rank[n][i][j]) for n in names) for j in ids if j != i}
        order = sorted(rrf, key=lambda j: -rrf[j])
        out[i] = {j: r for r, j in enumerate(order, 1)}
    return out


variants = {
    "object_only": rank["object"],
    "claims_only": rank["p1_claims"],
    "A_p1_claims+object": fused(["object", "p1_claims"]),
    "B_segments+object": fused(["object", "segment_lexical"]),
    "C_hybrid": fused(["object", "p1_claims", "segment_lexical"]),
}

refs = json.load(open(refs_path))
cases = []
for ref in refs:
    a, b = (by_title[title_of_index[ref[k].split(".")[0]]] for k in ("a", "b"))
    cases.append((ref, a, b))
K = [2, 4, 8, 16]
result = {"label": "offline idea-pair retrieval; references are single-assistant review, not human gold",
          "ideas": len(ids), "p1_claims": sum(len(v) for v in claim_vecs.values()),
          "native_segments": sum(len(s["segments"]) for s in segments.values()), "variants": {}}
for name, r in variants.items():
    best = {ref["id"]: min(r[a][b], r[b][a]) for ref, a, b in cases}
    pos = [ref["id"] for ref, _, _ in cases if ref["kind"] != "no_relation"]
    neg = [ref["id"] for ref, _, _ in cases if ref["kind"] == "no_relation"]
    cross = [ref["id"] for ref, a, b in cases if ref["kind"] != "no_relation"
             and (rows[int(ref["a"].split(".")[0])][0] != rows[int(ref["b"].split(".")[0])][0])]
    result["variants"][name] = {
        "recall_at_k": {k: round(sum(best[i] <= k for i in pos) / len(pos), 3) for k in K},
        "cross_language_recall_at_k": {k: round(sum(best[i] <= k for i in cross) / max(1, len(cross)), 3) for k in K},
        "mean_best_rank_positive": round(sum(best[i] for i in pos) / len(pos), 2),
        "negative_controls_within_8": sum(best[i] <= 8 for i in neg),
        "best_rank": best,
    }
result["positives"] = sum(ref["kind"] != "no_relation" for ref, _, _ in cases)
result["cross_language_positives"] = len(cross)

# Citation fidelity: does every P1 anchor and every historical evidence quote
# fall inside exactly one native segment of the same object?
anchors_total = anchors_inside = 0
for oid, proj in p1_claims.items():
    segs = segments.get(oid, {}).get("segments", [])
    for claim in proj.get("extraction", proj).get("claims", []):
        for span in claim.get("anchors", []):
            if span["field"] != "body":
                continue
            anchors_total += 1
            anchors_inside += any(s["start"] <= span["start_utf8"] and span["end_utf8"] <= s["end"] for s in segs)
evidence_total = evidence_inside = 0
for ref in refs:
    rel = ((ref.get("final") or {}).get("relation") or {}).get("assessment") or {}
    for ev in rel.get("evidence", []):
        q = ev["span"]["quote"]
        evidence_total += 1
        if ev["span"]["field"] == "title":
            evidence_inside += any(q == seg["title"].strip() for seg in segments.values())
        else:
            evidence_inside += any(q in s["text"] for seg in segments.values() for s in seg["segments"])
result["citation_fidelity"] = {
    "p1_body_anchors": anchors_total, "inside_one_segment": anchors_inside,
    "historical_evidence_quotes": evidence_total, "inside_one_segment_or_title_context": evidence_inside,
}
json.dump(result, open(out_path, "w"), indent=2, ensure_ascii=False)
print(json.dumps({k: v for k, v in result.items() if k != "variants"}, ensure_ascii=False))
for name, v in result["variants"].items():
    print(name, v["recall_at_k"], "xlang", v["cross_language_recall_at_k"], "mean", v["mean_best_rank_positive"],
          "neg<=8", v["negative_controls_within_8"])
