#!/usr/bin/env python3
"""Offline Phase 0 latency replay. Read-only; dispatches nothing.

Replays the measured per-request latencies of the cancelled clean-room run
through a model of the Phase 0 scheduler:

* jobs stay one-at-a-time per project (Phase 0 keeps leasing unchanged), so the
  P1 extraction barrier and each job's measured non-Muse time are kept as-is;
* inside a job, S2 and streamed P4 requests share one OpenCode ceiling (k);
* optionally, diagnostic selective-negative routing removes S2 requests for
  Drex negatives with p(no_relation) >= 0.90, no positive, no cue word, minus
  the expected audit sample (5% routine, 20% priority strata).

Every output is a projection from measured durations, not a measured run.
Usage: python3 -I phase0_latency_replay.py <cleanroom snapshot dir> [k ...]
"""
import heapq, json, random, sys
from collections import defaultdict
from datetime import datetime

CUES = ["instead of", "replaces", "replaced", "no longer", "supersede", "retire", "deprecat",
        "requires", "required", "prerequisite", "only if", "unless", "must not", "contradict",
        "вместо", "заменя", "замени", "вече не", "отменя", "отмени", "изисква", "задължително",
        "само ако", "освен ако", "не трябва", "противоречи"]
THRESHOLD = 0.90


def ts(text):
    base = text.split(" +")[0]
    if "." not in base:
        base += ".000000"
    return datetime.strptime(base.ljust(26, "0")[:26], "%Y-%m-%d %H:%M:%S.%f")


def makespan(durations, k):
    if not durations:
        return 0.0
    slots = [0.0] * k
    for d in durations:
        t = heapq.heappop(slots)
        heapq.heappush(slots, t + d)
    return max(slots)


def cyr(text):
    return any("Ѐ" <= c <= "ӿ" for c in text)


def closes(obs, rng):
    one = obs["payload"].get("one") or {}
    scores = one.get("drex_scores")
    if not scores or scores.get("choice") != "no_relation":
        return False
    p = scores["probabilities"].get("no_relation", 0.0)
    if p < THRESHOLD:
        return False
    inp = obs["payload"]["input"]
    a, b = inp["a"]["claim"]["statement"], inp["b"]["claim"]["statement"]
    if any(c in a.lower() or c in b.lower() for c in CUES):
        return False
    priority = cyr(a) != cyr(b) or p < THRESHOLD + 0.05 or len(inp.get("channels", {})) == 1
    return rng.random() >= (0.20 if priority else 0.05)


def main(snapshot, ks):
    audit = json.load(open(f"{snapshot}/audit.json"))
    requests = {r["id"]: r for r in json.load(open(f"{snapshot}/cg2_semantic_requests.json"))}
    observations = {(o["run_id"], o["candidate_id"]): o
                    for o in json.load(open(f"{snapshot}/cg2_semantic_observations.json"))}
    open_at, calls = {}, []
    for e in audit:
        state = e["event"].get("state")
        if state == "dispatch":
            open_at[e["request_id"]] = (ts(e["at"]), e["operation"])
        elif state in ("response", "http_error") and e["request_id"] in open_at:
            start, op = open_at.pop(e["request_id"])
            calls.append((start, (ts(e["at"]) - start).total_seconds(), op, e["request_id"]))
    calls.sort()
    first, last = calls[0][0], max(c[0] for c in calls)
    wall = (ts(audit[-1]["at"]) - first).total_seconds()
    p1 = [c for c in calls if "extraction" in c[2]]
    p1_end = max(c[0] for c in p1)
    # Attribute every post-extraction Muse call to the job (run) active at that time.
    jobs, current = defaultdict(lambda: {"s2": [], "p4": []}), None
    for start, dur, op, rid in calls:
        if "extraction" in op:
            continue
        if op.startswith("cg2.semantic"):
            current = requests[rid]["run_id"]
            jobs[current]["s2"].append((dur, requests[rid]["candidates"]))
        elif current:
            jobs[current]["p4"].append(dur)
    muse_busy = sum(c[1] for c in calls)
    native = wall - muse_busy
    p1_busy = sum(c[1] for c in p1)
    rows = []
    for k in ks:
        for selective in (False, True):
            rng = random.Random(2041)
            total = p1_busy
            s2_count = 0
            for run, job in jobs.items():
                s2 = []
                for dur, candidates in job["s2"]:
                    obs = observations.get((run, candidates[0]))
                    if selective and obs and closes(obs, rng):
                        continue
                    s2.append(dur)
                s2_count += len(s2)
                total += makespan(s2 + job["p4"], k)
            rows.append({"k": k, "selective": selective, "s2_requests": s2_count,
                         "projected_wall_s": round(total + native), "muse_s": round(total)})
    print(json.dumps({
        "measured": {"wall_s": round(wall), "muse_busy_s": round(muse_busy), "non_muse_s": round(native),
                      "p1_busy_s": round(p1_busy), "s2_requests": sum(len(j["s2"]) for j in jobs.values()),
                      "p4_requests": sum(len(j["p4"]) for j in jobs.values()), "jobs": len(jobs)},
        "assumptions": ["per-project job leasing unchanged", "non-Muse time (Drex, embeddings, native) held at measured value",
                        "P4 calls kept even when their candidate would close (conservative)",
                        "cue lexicon applied; anchored-prerequisite signal not reproduced (optimistic)",
                        "audit sample drawn with a fixed pseudo-random seed at the expected rates"],
        "projections": rows}, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1], [int(k) for k in sys.argv[2:]] or [1, 2, 4, 6])
