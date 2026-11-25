#!/usr/bin/env python3
"""CGv2.5 qualification live-run analysis. Read-only (opens databases with mode=ro).

Usage: python3 -I cg25_analyze.py <profile dir> <project id> <watch.jsonl> <pressed-at ISO> [<end ISO>]

Everything reported here is measured from retained records of the live run:
the protected Muse provider audit, the Drex/embedding/step timing log, the
native SQLite ledger, the step-spend ledger and the read-only watcher.
"""
import collections, json, re, sqlite3, sys
from datetime import datetime, timezone


def ts(text):
    """Parse audit ('2026-11-25 8:27:48.1 +00:00:00', unpadded hour) and ISO timestamps."""
    text = text.strip()
    match = re.match(r"(\d+-\d+-\d+)[ T](\d+):(\d+):([\d.]+)", text)
    if match:
        day, hour, minute, second = match.groups()
        return datetime.strptime(f"{day} {int(hour):02d}:{minute}:{float(second):09.6f}",
                                 "%Y-%m-%d %H:%M:%S.%f").replace(tzinfo=timezone.utc)
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def pct(values, p):
    if not values:
        return None
    values = sorted(values)
    rank = max(1, min(len(values), int(-(-p * len(values) // 1))))
    return round(values[rank - 1], 3)


def intervals(path, key_fn):
    """Pair dispatch with response/failure per request id."""
    opened, done, dispatch_counts = {}, [], collections.Counter()
    for line in open(path):
        record = json.loads(line)
        event = record.get("event", record)
        state = event.get("state")
        rid = record.get("request_id")
        key = key_fn(record)
        if key is None:
            continue
        if state == "dispatch":
            dispatch_counts[(key, rid)] += 1
            opened[(key, rid)] = ts(record["at"])
        elif state in ("response", "failure", "http_error") and (key, rid) in opened:
            start = opened.pop((key, rid))
            done.append((key, start, ts(record["at"]), state, record))
    return done, opened, dispatch_counts


def peak(spans):
    events = sorted([(s, 1) for s, _ in spans] + [(e, -1) for _, e in spans])
    live = best = 0
    for _, delta in events:
        live += delta
        best = max(best, live)
    return best


def main():
    profile, project, watch, pressed = sys.argv[1:5]
    t0 = ts(pressed)
    timeline = [json.loads(l) for l in open(watch)]
    for row in timeline:
        row["dt"] = (ts(row["at"]) - t0).total_seconds()
    end = ts(sys.argv[5]) if len(sys.argv) > 5 else None
    if end is None:
        drained = [r for r in timeline if r["dt"] > 20 and r.get("queued_sources") == 0 and r.get("jobs_running") == 0]
        end = ts(drained[0]["at"]) if drained else ts(timeline[-1]["at"])
    typed = lambda r: r.get("possible", 0) + r.get("agreed", 0) + r.get("confirmed", 0)
    first_relation = next((r for r in timeline if typed(r) > 0), None)
    first_agreed = next((r for r in timeline if r.get("agreed", 0) > 0), None)
    first_related = next((r for r in timeline if r.get("object_vectors", 0) >= 2), None)
    first_segments = next((r for r in timeline if r.get("segment_projections", 0) > 0), None)
    all_segmented = next((r for r in timeline if r.get("segment_projections", 0) >= 40), None)

    # ---- providers
    audit = f"{profile}/graph-generation-{project}.jsonl"
    timing = f"{profile}/graph-timing-{project}.jsonl"
    stage_of = lambda r: ("reasoner" if "reasoner" in r.get("operation", "") else
                          "p1" if "extraction" in r.get("operation", "") else
                          "s2" if r.get("operation", "").startswith("cg2.semantic") else
                          "p4" if "verification" in r.get("operation", "") else None)
    muse, muse_open, muse_dispatch = intervals(audit, stage_of)
    other, other_open, other_dispatch = intervals(timing, lambda r: r.get("provider") if r.get("provider") in ("drex", "openai") else None)
    spans = collections.defaultdict(list)
    for key, start, stop, state, record in muse + other:
        spans[key].append((start, stop))
    wall = (end - t0).total_seconds()
    providers = {}
    for key, items in sorted(spans.items()):
        lat = [(e - s).total_seconds() for s, e in items]
        family = "opencode" if key in ("p1", "s2", "p4", "reasoner") else key
        providers[key] = {
            "requests": len(items), "p50_s": pct(lat, .5), "p95_s": pct(lat, .95), "max_s": round(max(lat), 3),
            "busy_s": round(sum(lat), 1), "peak_in_flight": peak(items),
            "first_dispatch_s": round((min(s for s, _ in items) - t0).total_seconds(), 1),
            "last_response_s": round((max(e for _, e in items) - t0).total_seconds(), 1),
        }
    opencode = spans["p1"] + spans["s2"] + spans["p4"] + spans["reasoner"]
    families = {"opencode": (opencode, 8), "drex": (spans["drex"], 3), "openai": (spans["openai"], 4)}
    utilization = {f: {"peak_in_flight": peak(s), "ceiling": c,
                       "utilization_of_ceiling": round(sum((e - b).total_seconds() for b, e in s) / (wall * c), 3) if wall else None}
                   for f, (s, c) in families.items()}
    all_spans = opencode + spans["drex"] + spans["openai"]
    unanswered = {"muse": len(muse_open), "drex_openai": len(other_open)}
    duplicate_dispatch = {"muse": sum(1 for v in muse_dispatch.values() if v > 1),
                          "drex_openai": sum(1 for v in other_dispatch.values() if v > 1)}
    allowance = 0.0
    muse_tokens = collections.Counter()
    for line in open(audit):
        r = json.loads(line)
        if r["event"].get("state") == "response":
            u = r["event"].get("usage") or {}
            allowance += (u.get("opencode") or {}).get("allowance") or 0
            muse_tokens[stage_of(r) + "_in"] += u.get("input_tokens") or 0
            muse_tokens[stage_of(r) + "_out"] += u.get("output_tokens") or 0
    drex_tokens = sum((r[4].get("input_tokens") or 0) for r in other if r[0] == "drex")
    embed_tokens = sum((r[4].get("input_tokens") or 0) for r in other if r[0] == "openai")
    drex_failures = collections.Counter(r[4].get("failure") for r in other if r[0] == "drex" and r[3] == "failure")
    steps = [json.loads(l) for l in open(timing) if '"worker"' in l]
    step_results = collections.Counter(s.get("result") for s in steps if s.get("state") == "step_end")

    # ---- native ledger
    c = sqlite3.connect(f"file:{profile}/arthur.db?mode=ro", uri=True)
    q = lambda sql, *a: c.execute(sql, a).fetchall()
    runs = "SELECT id FROM cg2_semantic_runs WHERE project_id=?"
    requests = q(f"SELECT stage,state,accounting FROM cg2_semantic_requests WHERE run_id IN ({runs})", project)
    req_states = collections.Counter((s, st) for s, st, _ in requests)
    estimated = sum(1 for _, _, a in requests if a and json.loads(a).get("estimated"))
    failures = collections.Counter((s, (json.loads(a) or {}).get("failure")) for s, _, a in requests if a)
    charged = sum((json.loads(a) or {}).get("charged_microusd", 0) for _, _, a in requests if a)
    dup_pairs = q(f"""SELECT count(*) FROM (SELECT min(json_extract(payload,'$.input.pair.a'),json_extract(payload,'$.input.pair.b')) lo,
        max(json_extract(payload,'$.input.pair.a'),json_extract(payload,'$.input.pair.b')) hi FROM cg2_semantic_observations
        WHERE run_id IN ({runs}) AND json_extract(payload,'$.one') IS NOT NULL GROUP BY lo,hi HAVING count(*)>1)""", project)[0][0]
    dup_attempts = q(f"SELECT count(*) FROM (SELECT 1 FROM cg2_semantic_attempts WHERE run_id IN ({runs}) GROUP BY run_id,candidate_id,stage HAVING count(*)>1)", project)[0][0]
    verification = q(f"SELECT state,accounting FROM cg2_verification_attempts WHERE run_id IN ({runs})", project)
    dup_verify = q(f"SELECT count(*) FROM (SELECT 1 FROM cg2_verification_attempts WHERE run_id IN ({runs}) GROUP BY run_id,candidate_id HAVING count(*)>1)", project)[0][0]
    observations = [json.loads(p) for (p,) in q(f"SELECT payload FROM cg2_semantic_observations WHERE run_id IN ({runs})", project)]
    jobs = collections.Counter(s for (s,) in q("SELECT state FROM cg2_evolution_jobs WHERE project_id=?", project))
    reasons = collections.Counter()
    for (d,) in q("SELECT a.diagnostic FROM cg2_evolution_attempts a JOIN cg2_evolution_jobs j ON j.id=a.job_id WHERE j.project_id=? AND a.diagnostic IS NOT NULL", project):
        for r in json.loads(d).get("reasons", []):
            reasons[r] += 1
    deltas = q("SELECT count(*) FROM cg2_discovery_deltas WHERE project_id=?", project)[0][0]
    relations = [json.loads(p) for (p,) in q("SELECT payload FROM cg2_claim_relations WHERE project_id=?", project)]
    rel_status = collections.Counter()
    rel_kind = collections.Counter()
    for r in relations:
        status = r.get("status"); reason = r.get("reason")
        rel_status[f"{status}:{reason}"] += 1
        rel_kind[r.get("kind")] += 1
    claims = q("SELECT count(*) FROM cg2_claim_projections WHERE project_id=? AND json_extract(payload,'$.status')='complete'", project)[0][0]
    vectors = q("SELECT count(*) FROM cg2_embeddings WHERE project_id=?", project)[0][0]

    # ---- routing (diagnostic; Muse agreement is not truth)
    route = collections.Counter(); strata = collections.Counter(); reason_counts = collections.Counter()
    audited_disagree = closed_negatives = audited = 0
    for o in observations:
        r = o.get("route") or {}
        rs = r.get("reasons") or []
        sample = r.get("sample") or {}
        for x in rs:
            reason_counts[x] += 1
        if o.get("one") is None:
            route["no_s1"] += 1
        elif not rs:
            closed_negatives += 1
            strata[r.get("stratum")] += 1
        else:
            route["escalated"] += 1
        if sample.get("sampled"):
            audited += 1
            two = ((o.get("two") or {}).get("judgement") or {}).get("verdict") or {}
            if (two.get("detail") or {}).get("outcome") == "relation":
                audited_disagree += 1

    # ---- CGv2.5 ledger
    s1_batches = [json.loads(cands) for (cands,) in q(f"SELECT candidates FROM cg2_semantic_requests WHERE stage='one' AND run_id IN ({runs})", project)]
    batch_sizes = collections.Counter(len(b) for b in s1_batches)
    rr = q("SELECT state, partners, accounting, response, created_at FROM cg25_reasoner_requests WHERE project_id=?", project)
    partners_per = collections.Counter(len(json.loads(p)) for _, p, _, _, _ in rr)
    rr_failures = collections.Counter((json.loads(resp) or {}).get("failure") for st, _, _, resp, _ in rr if resp and (json.loads(resp) or {}).get("failure"))
    rr_tokens = collections.Counter()
    for _, _, acc, _, _ in rr:
        if acc:
            a = json.loads(acc); rr_tokens["in"] += a.get("input_tokens") or 0; rr_tokens["out"] += a.get("output_tokens") or 0
    rejections = collections.Counter(); proposals = unrelated = unresolved = 0
    for _, _, _, resp, _ in rr:
        o = ((json.loads(resp) or {}).get("outcome") if resp else None) or {}
        proposals += len(o.get("proposals", [])); unrelated += len(o.get("unrelated", [])); unresolved += len(o.get("unresolved", []))
        for rej in o.get("rejections", []):
            rejections[rej.get("reason")] += 1
    rel25 = [(t, k, json.loads(p)) for t, k, p in q("SELECT tier, kind, payload FROM cg25_relations WHERE project_id=?", project)]
    tiers = collections.Counter(t for t, _, _ in rel25)
    tier_kind = collections.Counter(f"{t}:{k}" for t, k, _ in rel25)
    held = collections.Counter(((p.get("agreement") or {}).get("held_by") or "none") for t, _, p in rel25 if t not in ("stale", "rejected"))
    drex_vote = collections.Counter(("agrees" if (p.get("agreement") or {}).get("drex_agrees") else
                                     "silent" if (p.get("agreement") or {}).get("drex_silent") else "disagrees")
                                    for t, _, p in rel25 if t not in ("stale", "rejected"))
    multi = collections.Counter()
    for t, k, p in rel25:
        if t in ("stale", "rejected"): continue
        pr = p["proposal"]; multi[tuple(sorted((pr["source"]["object"], pr["target"]["object"])))] += 1
    pairs = collections.Counter(st for (st,) in q("SELECT state FROM cg25_idea_pairs WHERE project_id=?", project))
    audit_only = collections.Counter()
    for o in observations:
        r = o.get("route") or {}
        if o.get("one") and not (r.get("reasons") or []) and (r.get("sample") or {}).get("sampled"):
            audit_only["sampled_closed_negative_claim_pairs"] += 1
    cg25 = {
        "drex_batch_sizes": dict(batch_sizes), "drex_requests": len(s1_batches),
        "drex_claim_pairs": sum(len(b) for b in s1_batches),
        "reasoner": {"requests": len(rr), "states": dict(collections.Counter(st for st, *_ in rr)),
                     "partners_per_request": dict(partners_per), "failures": dict(rr_failures), "tokens": dict(rr_tokens),
                     "proposals": proposals, "unrelated_partners": unrelated, "unresolved_partners": unresolved,
                     "rejections": dict(rejections)},
        "idea_pairs": dict(pairs),
        "relations": {"tiers": dict(tiers), "tier_kind": dict(tier_kind), "held_by": dict(held),
                      "drex_vote_on_cited_propositions": dict(drex_vote),
                      "idea_pairs_with_multiple_relations": sum(1 for v in multi.values() if v > 1)},
        "audit": dict(audit_only),
        "milestones_s": {k: (round(v["dt"], 1) if v else None) for k, v in {
            "first_segment_projection": first_segments, "all_40_segmented": all_segmented,
            "first_related_available": first_related, "first_typed_relation": first_relation,
            "first_agreed": first_agreed}.items()},
    }

    # ---- spend ledger
    s = sqlite3.connect(f"file:{profile}/graph-diagnostic-spend.sqlite?mode=ro", uri=True)
    holds = s.execute("SELECT count(*),coalesce(sum(reserved),0) FROM holds WHERE id GLOB 'step:*'").fetchone()
    settled = s.execute("SELECT count(*),coalesce(sum(reported),0),coalesce(sum(unresolved),0) FROM step_settlements").fetchone()
    unsettled = s.execute("SELECT count(*) FROM holds h LEFT JOIN step_settlements t ON t.id=h.id WHERE t.id IS NULL AND h.id GLOB 'step:*'").fetchone()[0]

    s1_db = sum(v for (st, _), v in req_states.items() if st == "one")
    s2_db = sum(v for (st, _), v in req_states.items() if st == "two")
    report = {
        "label": "measured (live run)",
        "pressed_at": t0.isoformat(), "bounded_completion_at": end.isoformat(),
        "bounded_completion_s": round(wall, 1),
        "time_to_first_typed_relation_s": round(first_relation["dt"], 1) if first_relation else None,
        "corpus": {"ideas": 40, "claims_complete_sources": claims, "vectors": vectors},
        "providers": providers, "provider_families": utilization,
        "max_concurrent_requests_all_providers": peak(all_spans),
        "unanswered_dispatches": unanswered, "duplicate_dispatch_ids": duplicate_dispatch,
        "usage": {"go_allowance": round(allowance, 6), "muse_tokens": dict(muse_tokens),
                  "drex_input_tokens": drex_tokens, "drex_usd_at_0.03_per_M": round(drex_tokens * 0.03 / 1e6, 6),
                  "embedding_input_tokens": embed_tokens, "drex_failures": dict(drex_failures)},
        "native_ledger": {
            "semantic_requests": {f"{k[0]}:{k[1]}": v for k, v in req_states.items()},
            "request_failures": {f"{k[0]}:{k[1]}": v for k, v in failures.items()},
            "estimated_usage_requests": estimated, "charged_microusd_configured": charged,
            "verification_attempts": dict(collections.Counter(st for st, _ in verification)),
            "duplicate_unordered_pair_classifications": dup_pairs, "duplicate_attempt_rows": dup_attempts,
            "duplicate_verification_attempts": dup_verify,
        },
        "reconciliation": {
            "s2_audit_vs_db": [providers.get("s2", {}).get("requests", 0), s2_db],
            "drex_timing_vs_db": [providers.get("drex", {}).get("requests", 0), s1_db],
        },
        "jobs": dict(jobs), "job_reasons": dict(reasons), "discovery_deltas": deltas, "worker_steps": dict(step_results),
        "relations": {"total": len(relations), "status": dict(rel_status), "kind": dict(rel_kind)},
        "routing": {"observations": len(observations), "closed_negatives": closed_negatives,
                    "escalated": route["escalated"], "no_s1_answer": route["no_s1"],
                    "audit_sampled": audited, "audit_s2_positive": audited_disagree,
                    "closed_strata": dict(strata), "escalation_reasons": dict(reason_counts)},
        "spend_ledger": {"step_holds": holds[0], "step_reserved_microusd": holds[1], "settled_steps": settled[0],
                         "settled_reported_microusd": settled[1], "settled_unresolved_microusd": settled[2],
                         "unsettled_step_holds": unsettled},
        "timeline_points": len(timeline),
        "cg25": cg25,
    }
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
