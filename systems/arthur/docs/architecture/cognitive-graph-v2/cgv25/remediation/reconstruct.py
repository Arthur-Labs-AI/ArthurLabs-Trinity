import json, sqlite3, sys
db, out = sys.argv[1:3]
c = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
title = {o: t for o, t in c.execute("SELECT id,title FROM knowledge_objects")}
oid = {t: o for o, t in title.items()}
def idea(obj, rev):
    t, b = c.execute("SELECT title, body FROM thought_revisions WHERE id=?", (rev,)).fetchone()
    p = c.execute("SELECT payload FROM cg2_claim_projections WHERE object_id=? AND revision_id=? AND extractor='cg25.segments.1'", (obj, rev)).fetchone()
    claims = json.loads(p[0])["claims"] if p else []
    segs = [(cl["id"], cl["anchors"][0]) for cl in claims if cl["anchors"][0]["field"] == "body"]
    return {"object": obj, "revision": rev, "title": t, "body": b, "segments": [{"segment": i, "text": b.encode()[a["start_utf8"]:a["end_utf8"]].decode(), "claim": cid} for i, (cid, a) in enumerate(segs)]}
result = {}
for label, prefix in [("cycle2", "8b32a5eb"), ("cycle4", "16607a8e"), ("cold_supersedes", "54633464")]:
    rid, f, job, frev, partners, resp, acc, created = c.execute("SELECT id, focus_object, job_id, focus_revision, partners, response, accounting, created_at FROM cg25_reasoner_requests WHERE id LIKE ?", (prefix + "%",)).fetchone()
    partners = json.loads(partners)
    focus = idea(f, frev)
    claim_seg = {s["claim"]: (focus["object"], s["segment"]) for s in focus["segments"]}
    ps = [idea(p["object"], p["revision"]) for p in partners]
    for p in ps:
        for s in p["segments"]: claim_seg[s["claim"]] = (p["object"], s["segment"])
    plan = json.loads(c.execute("SELECT plan FROM cg2_evolution_jobs WHERE id=?", (job,)).fetchone()[0] or "{}")
    run = plan.get("run")
    hints = {p["object"]: [] for p in ps}
    for (payload,) in c.execute("SELECT payload FROM cg2_semantic_observations WHERE run_id=?", (run,)):
        o = json.loads(payload)
        eff = ((o.get("effective") or {}).get("judgement") or {}).get("verdict") or {}
        if (eff.get("detail") or {}).get("outcome") == "no_relation": continue
        a, b = o["input"]["a"]["claim"]["id"], o["input"]["b"]["claim"]["id"]
        if a in claim_seg and b in claim_seg:
            (oa, sa), (ob, sb) = claim_seg[a], claim_seg[b]
            one = ((o.get("one") or {}).get("judgement") or {}).get("verdict")
            if oa == f and ob in hints: hints[ob].append({"look_first": [sa, sb], "drex": one})
            elif ob == f and oa in hints: hints[oa].append({"look_first": [sb, sa], "drex": one})
    wire = {"focus": {"title": focus["title"], "segments": [{"segment": s["segment"], "text": s["text"]} for s in focus["segments"]]},
            "partners": [{"partner": f"P{i+1}", "title": p["title"], "segments": [{"segment": s["segment"], "text": s["text"]} for s in p["segments"]],
                          "look_first": [h["look_first"] for h in hints[p["object"]]]} for i, p in enumerate(ps)]}
    result[label] = {"request_id": rid, "created_at": created, "accounting": json.loads(acc) if acc else None,
                     "reconstructed_wire_input": wire, "drex_votes_not_shown_to_reasoner": {title[k]: [h["drex"] for h in v] for k, v in hints.items()},
                     "stored_validated_outcome": json.loads(resp)["outcome"] if resp else None,
                     "partners": [title[p["object"]] for p in partners]}
json.dump(result, open(out, "w"), indent=2, ensure_ascii=False)
for k, v in result.items():
    print("==", k, v["request_id"][:8], v["partners"], v["accounting"])
    print(json.dumps(v["reconstructed_wire_input"], ensure_ascii=False)[:2600])
    print("outcome:", json.dumps(v["stored_validated_outcome"], ensure_ascii=False)[:1600])
    print("drex:", json.dumps(v["drex_votes_not_shown_to_reasoner"], ensure_ascii=False)[:700])
