"""D6: proposition-level Drex agreement breakdown for every CGv2.5 relation (read-only)."""
import json, sqlite3, sys, collections
db, out = sys.argv[1:3]
c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
title = {o: t for o, t in c.execute("SELECT id,title FROM knowledge_objects")}
segidx = {}  # claim id -> (object, revision, segment index)
for obj, rev, payload in c.execute("SELECT object_id, revision_id, payload FROM cg2_claim_projections WHERE extractor='cg25.segments.1'"):
    i = 0
    for cl in json.loads(payload)["claims"]:
        if cl["anchors"][0]["field"] == "body":
            segidx[cl["id"]] = (obj, rev, i); i += 1
votes = collections.defaultdict(list)  # (endpointA, endpointB) unordered revision pair -> [(segA, segB, label)]
for (payload,) in c.execute("SELECT payload FROM cg2_semantic_observations"):
    o = json.loads(payload)
    one = ((o.get("one") or {}).get("judgement") or {}).get("verdict") or {}
    if one.get("state") != "classified": continue
    a, b = segidx.get(o["input"]["a"]["claim"]["id"]), segidx.get(o["input"]["b"]["claim"]["id"])
    if not a or not b: continue
    d = one["detail"]
    label = ("no_relation", None) if d.get("outcome") == "no_relation" else (d["kind"], d["direction"])
    votes[frozenset((a[:2], b[:2]))].append((a, b, label))
rows, cats = [], collections.Counter()
for tier, kind, payload, created in c.execute("SELECT tier, kind, payload, created_at FROM cg25_relations"):
    p = json.loads(payload)["proposal"]
    src, tgt = (p["source"]["object"], p["source"]["revision"]), (p["target"]["object"], p["target"]["revision"])
    cited = {(s, t) for s in p["source_segments"] for t in p["target_segments"]}
    vs = votes.get(frozenset((src, tgt)), [])
    on_cited, other = [], []
    for a, b, label in vs:
        # orient each vote source->target as the relation is oriented
        if a[:2] == src: pair, lab = (a[2], b[2]), label
        else:
            pair = (b[2], a[2])
            k, d = label
            lab = (k, {"a_to_b": "b_to_a", "b_to_a": "a_to_b"}.get(d, d))
        (on_cited if pair in cited else other).append(lab)
    want = "symmetric" if p["symmetric"] else "a_to_b"
    agree = [l for l in on_cited if l == (kind, want)]
    if agree: cat = "agrees_on_cited_pair"
    elif any(l[0] == kind for l in on_cited): cat = "direction_disagreement"
    elif on_cited and all(l[0] == "no_relation" for l in on_cited): cat = "drex_no_relation_on_cited_pair"
    elif on_cited: cat = "drex_other_kind_on_cited_pair"
    elif other and any(l == (kind, want) for l in other): cat = "different_endpoints_agreeing_elsewhere"
    elif other: cat = "different_endpoints_no_agreement"
    else: cat = "no_drex_vote_for_idea_pair"
    multi = len(p["source_segments"]) > 1 or len(p["target_segments"]) > 1
    cats[cat] += 1
    if multi: cats["(granularity: multi-segment citation)"] += 1
    rows.append({"tier": tier, "kind": kind, "source": title[src[0]], "target": title[tgt[0]], "category": cat,
                 "multi_segment": multi, "cited_pairs": sorted(cited), "votes_on_cited": on_cited, "votes_elsewhere": other})
json.dump({"categories": dict(cats), "relations": rows}, open(out, "w"), indent=2, ensure_ascii=False)
print(json.dumps(dict(cats), indent=1))
