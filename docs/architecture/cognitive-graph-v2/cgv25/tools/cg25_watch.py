#!/usr/bin/env python3
"""Read-only progress watcher for the CGv2.5 qualification run.

Opens the live profile database with mode=ro (a WAL reader never blocks the
app's writer) and records a timestamped timeline every 0.5 s until stopped.
Usage: python3 -I cg25_watch.py <arthur.db> <project-id> <out.jsonl>
"""
import json, sqlite3, sys, time
from datetime import datetime, timezone

db, project, out = sys.argv[1:4]
QUERIES = {
    "claims_complete": "SELECT count(*) FROM cg2_claim_projections WHERE project_id=? AND json_extract(payload,'$.status')='complete'",
    "embeddings": "SELECT count(*) FROM cg2_embeddings WHERE project_id=?",
    "jobs_running": "SELECT count(*) FROM cg2_evolution_jobs WHERE project_id=? AND state='running'",
    "relations": "SELECT count(*) FROM cg2_claim_relations WHERE project_id=?",
    "s1_requests": "SELECT count(*) FROM cg2_semantic_requests r JOIN cg2_semantic_runs u ON u.id=r.run_id WHERE u.project_id=? AND r.stage='one'",
    "s2_requests": "SELECT count(*) FROM cg2_semantic_requests r JOIN cg2_semantic_runs u ON u.id=r.run_id WHERE u.project_id=? AND r.stage='two'",
    "inflight": "SELECT count(*) FROM cg2_semantic_requests r JOIN cg2_semantic_runs u ON u.id=r.run_id WHERE u.project_id=? AND r.state='in_flight'",
    "p4_attempts": "SELECT count(*) FROM cg2_verification_attempts v JOIN cg2_semantic_runs u ON u.id=v.run_id WHERE u.project_id=?",
    "queued_sources": "SELECT count(*) FROM cg2_evolution_sources WHERE project_id=? AND generation>consumed",
    "segment_projections": "SELECT count(*) FROM cg2_claim_projections WHERE project_id=? AND extractor='cg25.segments.1'",
    "object_vectors": "SELECT count(*) FROM cg2_embeddings WHERE project_id=? AND claim_id='' AND vector IS NOT NULL",
    "deltas": "SELECT count(*) FROM cg2_discovery_deltas WHERE project_id=?",
    "reasoner_requests": "SELECT count(*) FROM cg25_reasoner_requests WHERE project_id=?",
    "reasoner_in_flight": "SELECT count(*) FROM cg25_reasoner_requests WHERE project_id=? AND state='in_flight'",
    "reasoner_uncertain": "SELECT count(*) FROM cg25_reasoner_requests WHERE project_id=? AND state='uncertain'",
    "idea_pairs": "SELECT count(*) FROM cg25_idea_pairs WHERE project_id=?",
    "possible": "SELECT count(*) FROM cg25_relations WHERE project_id=? AND tier='possible'",
    "agreed": "SELECT count(*) FROM cg25_relations WHERE project_id=? AND tier='agreed'",
    "confirmed": "SELECT count(*) FROM cg25_relations WHERE project_id=? AND tier='confirmed'",
    "stale25": "SELECT count(*) FROM cg25_relations WHERE project_id=? AND tier='stale'",
}
start = time.time()
last = None
with open(out, "a") as f:
    while True:
        try:
            c = sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=0.2)
            row = {k: c.execute(q, (project,)).fetchone()[0] for k, q in QUERIES.items()}
            c.close()
        except sqlite3.Error as error:
            row = {"error": str(error)}
        snapshot = json.dumps(row, sort_keys=True)
        if snapshot != last:
            row["t"] = round(time.time() - start, 2)
            row["at"] = datetime.now(timezone.utc).isoformat()
            f.write(json.dumps(row) + "\n")
            f.flush()
            last = snapshot
        time.sleep(0.5)
