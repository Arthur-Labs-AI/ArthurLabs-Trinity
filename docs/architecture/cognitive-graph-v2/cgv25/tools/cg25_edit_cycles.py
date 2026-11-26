#!/usr/bin/env python3
"""CGv2.5 qualification single-idea edit cycles through the real Arthur Studio GUI.

Drives the app with the accessibility helper (tools/arthur_gui_ax.swift) and
measures each cycle from read-only database polling. Owner-authorized paid
inference only. Usage:
  python3 -I cg25_edit_cycles.py <ax binary> <pid> <profile dir> <project> <edit-plan.json> <out.jsonl> [first-cycle]
"""
import json, re, sqlite3, subprocess, sys, time
from datetime import datetime, timezone

AX, PID, PROFILE, PROJECT, PLAN, OUT = sys.argv[1:7]
FIRST = int(sys.argv[7]) if len(sys.argv) > 7 else 1
DB = f"file:{PROFILE}/arthur.db?mode=ro"

EDITS = [(c["title"], c["body"], c["purpose"] + " | expect: " + c["expect"]) for c in json.load(open(PLAN))["cycles"]]


def now():
    return datetime.now(timezone.utc)


def dump():
    out = subprocess.run([AX, PID, "dump"], capture_output=True, text=True).stdout
    return [line for line in out.splitlines() if re.match(r"^\d+ ", line)]


def find(pattern, lines=None):
    for line in lines or dump():
        if re.search(pattern, line):
            return int(line.split(" ", 1)[0])
    return None


def act(action, pattern, value=None, tries=8):
    for _ in range(tries):
        index = find(pattern)
        if index is not None:
            args = [AX, PID, action, str(index)] + ([value] if value is not None else [])
            result = subprocess.run(args, capture_output=True, text=True)
            if result.returncode == 0:
                return True
        time.sleep(0.5)
    raise RuntimeError(f"could not {action} {pattern}")


def q(sql, *args):
    c = sqlite3.connect(DB, uri=True, timeout=1)
    try:
        return c.execute(sql, args).fetchall()
    finally:
        c.close()


def counters(object_id):
    runs = "SELECT id FROM cg2_semantic_runs WHERE project_id=?"
    s1, s2 = q(f"SELECT coalesce(sum(stage='one'),0),coalesce(sum(stage='two'),0) FROM cg2_semantic_requests WHERE run_id IN ({runs})", PROJECT)[0]
    p4 = q(f"SELECT count(*) FROM cg2_verification_attempts WHERE run_id IN ({runs})", PROJECT)[0][0]
    reasoner = q("SELECT count(*) FROM cg25_reasoner_requests WHERE project_id=? AND (response IS NULL OR json_extract(response,'$.dispatched') IS NOT 0)", PROJECT)[0][0]
    tiers = dict(q("SELECT tier,count(*) FROM cg25_relations WHERE project_id=? GROUP BY 1", PROJECT))
    deltas = q("SELECT count(*) FROM cg2_discovery_deltas WHERE project_id=?", PROJECT)[0][0]
    attempts = q("SELECT count(*) FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id=a.job_id WHERE j.project_id=?", PROJECT)[0][0]
    jobs = q("SELECT count(*) FROM cg2_evolution_jobs WHERE project_id=?", PROJECT)[0][0]
    return {"s1": s1, "s2": s2, "p4": p4, "reasoner": reasoner, "tiers": tiers, "stale25": tiers.get("stale", 0),
            "deltas": deltas, "job_attempts": attempts, "jobs": jobs}


def object_state(object_id):
    revision = q("SELECT current_revision_id FROM knowledge_objects WHERE id=?", object_id)[0][0]
    segments = q("SELECT count(*) FROM cg2_claim_projections WHERE object_id=? AND revision_id=? AND extractor='cg25.segments.1'", object_id, revision)[0][0]
    vectors = q("SELECT count(*) FROM cg2_embeddings WHERE object_id=? AND revision_id=? AND claim_id='' AND vector IS NOT NULL", object_id, revision)[0][0]
    return revision, segments, vectors


def new_relations(object_id, revision, since):
    rows = []
    for tier, kind, direction, payload, created in q("SELECT tier,kind,direction,payload,created_at FROM cg25_relations WHERE project_id=?", PROJECT):
        p = json.loads(payload)["proposal"]
        ends = [(p["source"]["object"], p["source"]["revision"]), (p["target"]["object"], p["target"]["revision"])]
        if (object_id, revision) in ends and created >= since:
            title = lambda o: q("SELECT title FROM knowledge_objects WHERE id=?", o)[0][0]
            rows.append({"tier": tier, "kind": kind, "direction": direction, "source": title(p["source"]["object"]),
                         "target": title(p["target"]["object"]), "drex": (json.loads(payload).get("agreement") or {}).get("held_by"),
                         "source_quotes": [s["quote"] for s in p["source_spans"]], "target_quotes": [s["quote"] for s in p["target_spans"]],
                         "created_at": created})
    return rows


def focus_diagnostics(object_id, since_rowid):
    notes, index = [], None
    for (d,) in q("SELECT a.diagnostic FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id=a.job_id WHERE j.project_id=? AND j.object_id=? AND a.rowid>? AND a.diagnostic IS NOT NULL ORDER BY a.rowid", PROJECT, object_id, since_rowid):
        payload = json.loads(d)
        notes += [r for r in payload.get("reasons", []) if r.startswith(("scoped_", "cg25_"))]
        index = payload.get("index") or index
    return notes, index


def drained():
    running = q("SELECT count(*) FROM cg2_evolution_jobs WHERE project_id=? AND state='running'", PROJECT)[0][0]
    queued = q("SELECT count(*) FROM cg2_evolution_sources WHERE project_id=? AND generation>consumed", PROJECT)[0][0]
    return running == 0 and queued == 0


def run_cycle(n, title, body, intent):
    object_id = q("SELECT id FROM knowledge_objects WHERE project_id=? AND title=?", PROJECT, title)[0][0]
    if body is not None:
        act("press", r"AXButton \| Ideas \d+")
        time.sleep(1.5)
        act("press", r"AXCheckBox \| Idea " + re.escape(title))
        time.sleep(1.5)
        act("press", r"AXButton \| Revise \|")
        time.sleep(1.0)
        act("focus", r"AXTextArea \| Body \|")
        act("set", r"AXTextArea \| Body \|", body)
        time.sleep(0.5)
        if not any(body[:40] in line for line in dump()):
            raise RuntimeError("body value did not reach the editor")
        act("press", r"AXButton \| Save revision \|")
        time.sleep(1.5)
    saved = q("SELECT max(created_at) FROM thought_revisions WHERE object_id=?", object_id)[0][0]
    stored = q("SELECT body FROM knowledge_objects WHERE id=?", object_id)[0][0]
    if body is not None and stored != body:
        raise RuntimeError("revision was not stored")
    before = counters(object_id)
    rowid0 = q("SELECT coalesce(max(rowid),0) FROM cg2_evolution_attempts")[0][0]
    jobs0 = q("SELECT coalesce(max(rowid),0) FROM cg2_evolution_jobs")[0][0]
    act("press", r"AXButton \| Connections \|")
    time.sleep(1.5)
    act("press", r"AXButton \| Connect All \|")
    time.sleep(1.5)
    pressed = now()
    act("press", r"AXButton \| Run graph analysis \|")
    revision = object_state(object_id)[0]
    t_claims = t_vectors = t_relation = None
    quiet = 0
    started = time.time()
    while time.time() - started < 900:
        _, claims, vectors = object_state(object_id)
        elapsed = (now() - pressed).total_seconds()
        if claims and t_claims is None:
            t_claims = elapsed
        if vectors and t_vectors is None:
            t_vectors = elapsed
        if t_relation is None and new_relations(object_id, revision, pressed.isoformat().replace("+00:00", "Z")):
            t_relation = elapsed
        quiet = quiet + 1 if drained() and elapsed > 5 else 0
        if quiet >= 4:
            break
        time.sleep(0.5)
    done = (now() - pressed).total_seconds() - 1.5
    after = counters(object_id)
    rels = new_relations(object_id, revision, pressed.isoformat().replace("+00:00", "Z"))
    delta = {k: (after[k] - before[k]) for k in after if isinstance(after[k], int)}
    notes, index = focus_diagnostics(object_id, rowid0)
    touched = [t for (t,) in q("SELECT DISTINCT o.title FROM cg2_evolution_jobs j JOIN knowledge_objects o ON o.id=j.object_id WHERE j.project_id=? AND j.rowid>?", PROJECT, jobs0)]
    record = {
        "cycle": n, "title": title, "intent": intent, "edited_in_gui": body is not None, "revision_saved_at": saved,
        "run_pressed_at": pressed.isoformat(), "time_to_segments_s": t_claims, "time_to_related_ready_s": t_vectors,
        "time_to_first_new_relation_s": t_relation, "time_to_bounded_completion_s": round(done, 1),
        "provider_requests": {"drex": delta["s1"], "reasoner": delta["reasoner"], "s2": delta["s2"], "p4": delta["p4"]},
        "neighborhood": {"sources_run": len(touched), "titles": touched, "focus_notes": notes},
        "embedding_index_report": index,
        "stale_relations_invalidated": delta["stale25"], "discovery_delta_rows": delta["deltas"],
        "job_attempts": delta["job_attempts"], "tiers_before": before["tiers"], "tiers_after": after["tiers"],
        "new_relations": rels,
    }
    with open(OUT, "a") as f:
        f.write(json.dumps(record, ensure_ascii=False) + "\n")
    print(json.dumps({k: record[k] for k in ("cycle", "title", "time_to_related_ready_s", "time_to_first_new_relation_s",
                                              "time_to_bounded_completion_s", "provider_requests", "stale_relations_invalidated")}
                     | {"sources_run": len(touched), "new": [(r["tier"], r["kind"], r["source"], r["target"]) for r in rels]},
                     ensure_ascii=False), flush=True)


for n, (title, body, intent) in enumerate(EDITS, 1):
    if n >= FIRST:
        run_cycle(n, title, body, intent)
print("EDIT_CYCLES_DONE", flush=True)
