#!/usr/bin/env python3
"""Export only allowlisted facts from the isolated synthetic P6-A smoke."""
import hashlib
import json
import math
from pathlib import Path
import sqlite3
import struct
import sys

root = Path(sys.argv[1]).resolve()
events = [json.loads(line) for line in (root / "events.jsonl").read_text().splitlines()]
c = sqlite3.connect((root / "smoke.sqlite").as_uri() + "?mode=ro", uri=True)
project = next(event["project"] for event in events if event.get("state") == "started")
assert events[-1]["state"] == "passed"
assert c.execute("PRAGMA quick_check").fetchone() == ("ok",)
assert not c.execute("PRAGMA foreign_key_check").fetchall()
identity_raw, epoch = c.execute(
    "SELECT graph_embedding,updated_at FROM projects WHERE id=?", (project,)
).fetchone()
identity = json.loads(identity_raw)
assert (identity["provider"], identity["model"], identity["dimensions"]) == (
    "openai", "text-embedding-3-small", 1536
)
members = {
    row[0]: (row[1], row[2], row[3])
    for row in c.execute(
        """SELECT o.id,o.current_revision_id,coalesce(g.generation,0),o.title
        FROM knowledge_objects o LEFT JOIN cg2_membership_generation g ON g.object_id=o.id
        WHERE o.project_id=?""", (project,)
    )
}
assert len(members) == 3
projections = {}
for oid, revision, raw in c.execute(
    "SELECT object_id,revision_id,payload FROM cg2_claim_projections WHERE project_id=?", (project,)
):
    assert revision == members[oid][0]
    extraction = json.loads(raw)
    assert extraction["status"] == "complete"
    projections[oid] = (hashlib.sha256(raw.encode()).hexdigest(), extraction)
locked_space = hashlib.sha256(identity_raw.encode()).hexdigest()
vectors = 0
for oid, revision, generation, space, template, dim, vector in c.execute(
    """SELECT object_id,revision_id,generation,space,template,dimensions,vector
    FROM cg2_embeddings WHERE project_id=?""", (project,)
):
    assert (revision, generation) == members[oid][:2]
    assert (space, template, dim) == (locked_space, identity["inputTemplate"], 1536)
    floats = struct.unpack("<1536f", vector)
    assert all(map(math.isfinite, floats)) and abs(sum(x*x for x in floats) - 1) < 0.0002
    vectors += 1
assert vectors == 6
assert c.execute("SELECT cloud_consent FROM cg2_embedding_state WHERE project_id=?", (project,)).fetchone() == (1,)
semantic = c.execute(
    """SELECT provider,stage,enabled,generation FROM cg2_semantic_permissions
    WHERE project_id=? ORDER BY stage""", (project,)
).fetchall()
assert semantic == [("drex", "one", 1, 1), ("openai", "two", 1, 1)]
verify_grant = c.execute(
    "SELECT provider,enabled,generation FROM cg2_verification_permissions WHERE project_id=?", (project,)
).fetchall()
assert verify_grant == [("openai", 1, 1)]
for generation, state in c.execute("SELECT permission_generation,state FROM cg2_semantic_requests"):
    assert (generation, state) == (1, "finished")
for raw, state in c.execute("SELECT payload,state FROM cg2_verification_attempts"):
    assert state == "finished" and json.loads(raw)["permission_generation"] == 1
pairs = []
for raw, in c.execute("SELECT payload FROM cg2_semantic_observations"):
    observation = json.loads(raw)
    i = observation["input"]
    assert i["project_epoch"] == epoch
    names = []
    for side in [i["a"], i["b"]]:
        key = side["snapshot"]["key"]
        assert key["project"] == project
        oid = key["object"]
        assert (key["revision"], side["generation"]) == members[oid][:2]
        authoritative=c.execute("SELECT object_id,title,body FROM thought_revisions WHERE id=?",(key["revision"],)).fetchone()
        assert authoritative == (oid,side["snapshot"]["title"],side["snapshot"]["body"])

        assert side["publication"] == projections[oid][0]
        assert side["extraction"] == projections[oid][1]
        for claim in side["extraction"]["claims"]:
            for span in claim["anchors"] + claim["context"]:
                text = side["snapshot"][span["field"]].encode()
                assert text[span["start_utf8"]:span["end_utf8"]].decode() == span["quote"]
        names.append(members[oid][2].rsplit(" ", 1)[-1])
    pairs.append({"pair": "-".join(names), "s1": observation["one"]["judgement"]["verdict"],
                  "s2": observation["two"]["judgement"]["verdict"], "audit_sample": observation["route"]["sample"],
                  "reasons": observation["route"]["reasons"]})
assert all(row["audit_sample"] is None for row in pairs)
tokens = {}
for event in events:
    stage = event.get("stage")
    if stage in ("extraction", "verifier_probe") and "input_tokens" in event:
        row = tokens.setdefault(stage, [0, 0, 0])
        for i, key in enumerate(("input_tokens","output_tokens","estimated_microusd")):
            row[i] += event[key]
    elif stage == "embedding" and "report" in event:
        tokens[stage] = [event["report"]["reported_tokens"], 0, event["report"]["cost_microusd"]]
    elif stage == "semantic":
        for item in event["accounting"]:
            tokens[item["stage"]] = [item["input_tokens"], item["output_tokens"], item["charged_microusd"]]
    elif stage == "p4" and event["attempts"]:
        attempt = event["attempts"][0]
        row = attempt["usage"]
        tokens["p4"] = [row["input_tokens"], row["output_tokens"], row["cost_microusd"]]
        verifier = {k:attempt["reservation"]["descriptor"][k] for k in (
            "provider","model","revision","capability_version","max_input_bytes","max_output_tokens",
            "input_microusd_per_million","output_microusd_per_million"
        )}
        verifier["policy"] = json.loads(c.execute("SELECT payload FROM cg2_claim_relations").fetchone()[0])["policy"]
        assert any(e.get("stage")=="verifier_probe" and e.get("status")=="verified" for e in events)
relation = [json.loads(raw) for raw, in c.execute("SELECT payload FROM cg2_claim_relations")]
assert len(relation) == 1 and relation[0]["status"] == "verified" and relation[0]["kind"] == "contradicts"
assert sum(row[2] for row in tokens.values()) == 34345
print(json.dumps({"schema":"cg2.smoke.audit.1","smoke_commit":"0664fe8b98dd154447c91b654bf4e8f4835c3176",
    "events_sha256":hashlib.sha256((root/"events.jsonl").read_bytes()).hexdigest(),
    "embedding":{"provider":identity["provider"],"model":identity["model"],"dimensions":identity["dimensions"],
                 "template":identity["inputTemplate"],"verified_vectors":vectors},
    "source_and_permission_checks":"PASS","extraction_grant":"fixture-local assertion, no separate durable row",
    "coverage":events[-1]["partial_coverage"],"pairs":sorted(pairs,key=lambda x:x["pair"]),
    "verified":len(relation),"verifier":verifier,"usage_columns":["input_tokens","output_tokens","estimated_microusd"],
    "usage":tokens,"total_estimated_microusd":34345},ensure_ascii=False,indent=2,sort_keys=True))
