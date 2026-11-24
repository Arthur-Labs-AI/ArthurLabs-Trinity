#!/usr/bin/env python3
"""Offline Phase 0b replay: latency scenarios A-F and selective-routing metrics.

Read-only. Dispatches nothing. Inputs are retained evidence only.

  python3 -I phase0b_replay.py <cleanroom snapshot dir> [<copy of remediation-review-final arthur.db>]

Latency scenarios replay the *measured* per-request durations of the cancelled
clean-room run (11 classification jobs, 40 extraction attempts). The run was
cancelled before completion: none of these numbers is a completed 40-idea
benchmark, and every scenario other than A is a projection.

Labels in the output: "measured" comes straight from the provider audit;
"derived" is computed from measured gaps; "assumed" is a stated modelling
constant.
"""
import heapq, json, random, sqlite3, sys
from collections import defaultdict
from datetime import datetime

THRESHOLD = 0.90
CUES = ["instead of", "replaces", "replaced", "no longer", "supersede", "retire", "deprecat",
        "requires", "required", "prerequisite", "only if", "unless", "must not", "contradict",
        "вместо", "заменя", "замени", "вече не", "отменя", "отмени", "изисква", "задължително",
        "само ако", "освен ако", "не трябва", "противоречи"]
AUDIT_PRIORITY, AUDIT_ROUTINE = 0.20, 0.05

# Derived from the clean-room gap decomposition (see PHASE0B.md):
DREX_S = 2.07          # derived: 347 s of Drex-bearing boundary time / 168 requests
NATIVE_OLD_S = 0.39    # measured: p50 S2->S2 gap within a run (reserve+settle), pre-prefilter
NATIVE_NEW_S = NATIVE_OLD_S / 9.4  # derived: offline benchmark 70.6 -> 7.5 ms per request
EMBED_S = 0.5          # assumed: embedding request latency (not timestamped in evidence)
JOB_FIXED_S = 1.0      # assumed: lease, discovery, run creation and finish per job
REASONER_S = 12.0      # assumed: one CGv2.5 reasoner call (~2.5x measured S2 p50)
OPERATOR_GAP = ("11:48:48", "11:53:32")  # measured: restart after P4 v3 schema rejection


def ts(text):
    base = text.split(" +")[0]
    if "." not in base:
        base += ".000000"
    return datetime.strptime(base.ljust(26, "0")[:26], "%Y-%m-%d %H:%M:%S.%f")


def cyr(text):
    return any("Ѐ" <= c <= "ӿ" for c in text)


def cue(text):
    t = text.lower()
    return any(c in t for c in CUES)


# --------------------------------------------------------------------------- routing
def route(payload, rng):
    """Python mirror of cg25.selective-negative.diagnostic.1 (no prerequisite signal)."""
    one = payload.get("one") or {}
    judgement = one.get("judgement") or {}
    verdict = (judgement.get("verdict") or {})
    detail = verdict.get("detail") or {}
    scores = one.get("drex_scores") or {}
    p = (scores.get("probabilities") or {}).get("no_relation")
    a = payload["input"]["a"]["claim"]["statement"]
    b = payload["input"]["b"]["claim"]["statement"]
    reasons = []
    if detail.get("outcome") == "no_relation":
        if p is None or p < THRESHOLD:
            reasons.append("low_confidence")
    elif detail.get("outcome") == "relation":
        reasons.append("positive")
    else:
        reasons.append("abstain")
    if judgement.get("competing_kinds"):
        reasons.append("competing_kinds")
    if judgement.get("uncertainties"):
        reasons.append("uncertainty_marker")
    if cue(a) or cue(b):
        reasons.append("cue")
    mixed = cyr(a) != cyr(b)
    stratum = ("mixed_language" if mixed else "near_threshold" if p is not None and p < THRESHOLD + 0.05
               else "single_channel" if len(payload["input"].get("channels", {})) == 1 else "routine")
    audited = False
    if not reasons:
        audited = rng.random() < (AUDIT_ROUTINE if stratum == "routine" else AUDIT_PRIORITY)
    return reasons, stratum, audited


def routing_metrics(observation_sets):
    out = {}
    for name, rows in observation_sets.items():
        rng = random.Random(2041)
        n = closed = audited = 0
        reasons = defaultdict(int)
        strata = defaultdict(int)
        s2_positive_on_closed = s2_positive_on_audited = 0
        for payload in rows:
            if not (payload.get("one") or {}).get("drex_scores"):
                continue
            n += 1
            r, stratum, audit = route(payload, rng)
            for x in r:
                reasons[x] += 1
            two = ((payload.get("two") or {}).get("judgement") or {}).get("verdict") or {}
            s2_positive = (two.get("detail") or {}).get("outcome") == "relation"
            if not r:
                strata[stratum] += 1
                if audit:
                    audited += 1
                    s2_positive_on_audited += s2_positive
                else:
                    closed += 1
                    s2_positive_on_closed += s2_positive
        out[name] = {
            "classified_by_s1": n,
            "closed_without_s2": closed,
            "closed_share": round(closed / n, 4) if n else None,
            "audited_to_s2": audited,
            "escalated_to_s2": n - closed - audited,
            "s2_share": round((n - closed) / n, 4) if n else None,
            "escalation_reasons": dict(reasons),
            "cue_trigger_share": round(reasons["cue"] / n, 4) if n else None,
            "closed_strata": dict(strata),
            # Muse disagreement among closed negatives: NOT ground truth.
            "s2_positive_among_closed": s2_positive_on_closed,
            "s2_positive_among_audited": s2_positive_on_audited,
        }
    return out


# --------------------------------------------------------------------------- latency
def makespan(durations, k):
    slots = [0.0] * max(1, k)
    for d in durations:
        heapq.heappush(slots, heapq.heappop(slots) + d)
    return max(slots) if durations else 0.0


class Pools:
    """Global provider pools: earliest-free-slot scheduling with queue accounting."""

    def __init__(self, limits):
        self.slots = {p: [0.0] * k for p, k in limits.items()}
        self.busy = defaultdict(float)
        self.wait = defaultdict(float)
        self.events = []

    def run(self, provider, ready, duration):
        slots = self.slots[provider]
        free = heapq.heappop(slots)
        start = max(ready, free)
        end = start + duration
        heapq.heappush(slots, end)
        self.busy[provider] += duration
        self.wait[provider] += start - ready
        self.events.append((start, 1))
        self.events.append((end, -1))
        return end

    def batch(self, provider, ready, durations):
        return max([self.run(provider, ready, d) for d in durations], default=ready)

    def peak(self):
        live = peak = 0
        for _, delta in sorted(self.events):
            live += delta
            peak = max(peak, live)
        return peak


def load(snapshot):
    audit = json.load(open(f"{snapshot}/audit.json"))
    requests = {r["id"]: r for r in json.load(open(f"{snapshot}/cg2_semantic_requests.json"))}
    observations = {(o["run_id"], o["candidate_id"]): o["payload"]
                    for o in json.load(open(f"{snapshot}/cg2_semantic_observations.json"))}
    pending, calls = {}, []
    for e in audit:
        state = e["event"].get("state")
        if state == "dispatch":
            pending[e["request_id"]] = (ts(e["at"]), e["operation"])
        elif state in ("response", "http_error") and e["request_id"] in pending:
            start, op = pending.pop(e["request_id"])
            calls.append((start, (ts(e["at"]) - start).total_seconds(), op, e["request_id"]))
    calls.sort()
    first = calls[0][0]
    wall = (ts(audit[-1]["at"]) - first).total_seconds()
    p1 = [c[1] for c in calls if "extraction" in c[2]]
    jobs, order, current = defaultdict(lambda: {"s2": [], "p4": []}), [], None
    for start, dur, op, rid in calls:
        if "extraction" in op:
            continue
        if op.startswith("cg2.semantic"):
            current = requests[rid]["run_id"]
            if current not in order:
                order.append(current)
            jobs[current]["s2"].append((dur, requests[rid]["candidates"][0]))
        elif current:
            jobs[current]["p4"].append(dur)
    drex = defaultdict(int)
    for r in requests.values():
        if r["stage"] == "one":
            drex[r["run_id"]] += 1
    timeouts = len([1 for _ in pending]) - 1  # last dispatch is the cancellation
    first_p4 = min(c[0] for c in calls if "verification" in c[2] and "diagnostic.4" in c[2])
    day = first.strftime("%Y-%m-%d ")
    gap = (ts(day + OPERATOR_GAP[1]) - ts(day + OPERATOR_GAP[0])).total_seconds()
    return {
        "wall": wall, "p1": p1, "jobs": jobs, "order": order, "drex": drex,
        "observations": observations, "first_p4_s": (first_p4 - first).total_seconds(),
        "operator_gap": gap, "timeouts": max(0, timeouts),
    }


def selective_subset(ev, job):
    rng = random.Random(2041)
    kept = []
    for dur, candidate in ev["jobs"][job]["s2"]:
        payload = ev["observations"].get((job, candidate))
        if payload is not None:
            reasons, _, audited = route(payload, rng)
            if not reasons and not audited:
                continue
        kept.append(dur)
    return kept


def scenario(ev, name, *, k_muse, k_drex, selective, native, p1_parallel, cross_source, no_p1=False,
             reasoner=False, jobs_in_flight=4):
    limits = {"opencode": k_muse, "drex": k_drex, "openai": 4 if (p1_parallel or no_p1) else 1}
    pools = Pools(limits)
    # Extraction: each source's own completion time (P1 shares the OpenCode pool).
    p1_ends = []
    if not no_p1:
        ready = 0.0
        for d in ev["p1"]:
            end = pools.run("opencode", 0.0 if p1_parallel else ready, d)
            ready = end
            p1_ends.append(end)
    else:
        p1_ends = [0.0] * len(ev["p1"])
    p1_ends.sort()
    # Indexing: one embedding request per source after its extraction.
    indexed = sorted(pools.run("openai", end, EMBED_S) for end in p1_ends)
    barrier = indexed[-1] if indexed else 0.0
    first_relation = None
    reasoner_calls = s2_calls = 0
    slots = [0.0] * (jobs_in_flight if cross_source else 1)
    finish = barrier
    for index, job in enumerate(ev["order"]):
        # Phase 0b: a source is eligible once *it* is indexed and its partners
        # are indexed enough to plan; earlier phases keep the global barrier.
        eligible = indexed[min(index, len(indexed) - 1)] if cross_source else barrier
        start = max(heapq.heappop(slots), eligible) + JOB_FIXED_S
        drex_end = pools.batch("drex", start, [DREX_S] * ev["drex"][job])
        if reasoner:
            calls = 1 if selective_subset(ev, job) else 0
            reasoner_calls += calls
            end = pools.batch("opencode", drex_end, [REASONER_S] * calls)
            relation_at = end if calls else None
        else:
            s2 = selective_subset(ev, job) if selective else [d for d, _ in ev["jobs"][job]["s2"]]
            s2_calls += len(s2)
            serial_native = native * len(s2)  # reservations serialize through the journal
            s2_end = max(pools.batch("opencode", drex_end, s2) if s2 else drex_end, drex_end + serial_native)
            p4 = ev["jobs"][job]["p4"]
            end = pools.batch("opencode", s2_end, p4) if p4 else s2_end
            relation_at = end if p4 else None
        if relation_at is not None and (first_relation is None or relation_at < first_relation):
            first_relation = relation_at
        heapq.heappush(slots, end)
        finish = max(finish, end)
    utilization = {p: round(pools.busy[p] / (finish * k), 3) for p, k in limits.items() if finish}
    return {
        "scenario": name, "label": "projection",
        "bounded_completion_s": round(finish), "time_to_first_typed_relation_s": round(first_relation or 0),
        "critical_path_s": {"p1_all_sources": round(max(p1_ends) if p1_ends and not no_p1 else 0),
                            "indexing_barrier": round(barrier), "classification_and_verification": round(finish - (barrier if not cross_source else 0))},
        "provider_utilization": utilization, "max_concurrent_requests": pools.peak(),
        "queue_wait_request_s": {p: round(w) for p, w in pools.wait.items()},
        "expensive_calls": {"s2": s2_calls, "reasoner": reasoner_calls,
                            "p4": 0 if reasoner else sum(len(ev["jobs"][j]["p4"]) for j in ev["order"])},
    }


def main():
    snapshot = sys.argv[1]
    ev = load(snapshot)
    out = {
        "evidence": {
            "label": "measured",
            "cancelled_partial_run": True,
            "wall_s": round(ev["wall"]),
            "operator_restart_s": round(ev["operator_gap"]),
            "unanswered_requests": ev["timeouts"],
            "classification_jobs": len(ev["order"]),
            "extraction_attempts": len(ev["p1"]),
            "first_verification_dispatch_s": round(ev["first_p4_s"]),
        },
        "constants": {"drex_s": [DREX_S, "derived"], "native_old_s": [NATIVE_OLD_S, "measured"],
                      "native_new_s": [round(NATIVE_NEW_S, 3), "derived"], "embed_s": [EMBED_S, "assumed"],
                      "job_fixed_s": [JOB_FIXED_S, "assumed"], "reasoner_s": [REASONER_S, "assumed"]},
        "scenarios": [
            {"scenario": "A original serial (measured, cancelled, partial)", "label": "measured",
             "bounded_completion_s": round(ev["wall"]),
             "time_to_first_typed_relation_s": round(ev["first_p4_s"]),
             "note": "includes a 284 s operator restart and two ~45 s provider timeouts"},
            scenario(ev, "A' serial replay (no operator gap, no timeouts)", k_muse=1, k_drex=1, selective=False,
                     native=NATIVE_OLD_S, p1_parallel=False, cross_source=False),
            scenario(ev, "B Phase 0a in-job concurrency", k_muse=4, k_drex=6, selective=False,
                     native=NATIVE_OLD_S, p1_parallel=False, cross_source=False),
            scenario(ev, "C Phase 0a + diagnostic selective routing", k_muse=4, k_drex=6, selective=True,
                     native=NATIVE_OLD_S, p1_parallel=False, cross_source=False),
            scenario(ev, "D Phase 0b concurrent extraction + reservation prefilter", k_muse=4, k_drex=6, selective=True,
                     native=NATIVE_NEW_S, p1_parallel=True, cross_source=False),
            scenario(ev, "E Phase 0b cross-source pipeline (4 jobs)", k_muse=4, k_drex=6, selective=True,
                     native=NATIVE_NEW_S, p1_parallel=True, cross_source=True),
            scenario(ev, "F CGv2.5 core without mandatory P1", k_muse=4, k_drex=6, selective=True,
                     native=NATIVE_NEW_S, p1_parallel=True, cross_source=True, no_p1=True, reasoner=True),
        ],
    }
    sets = {"cleanroom_partial": [o for o in ev["observations"].values()]}
    if len(sys.argv) > 2:
        c = sqlite3.connect(f"file:{sys.argv[2]}?mode=ro", uri=True)
        for name, project in [("muse_original_plus_incremental", "6e434e5e-8c40-4d3b-90f3-7661ee12f677"),
                              ("luna_project", "c91bdaf6-3b9c-4881-89bd-a0587e3b3f3a")]:
            sets[name] = [json.loads(p) for (p,) in c.execute(
                "SELECT o.payload FROM cg2_semantic_observations o JOIN cg2_semantic_runs r ON r.id=o.run_id WHERE r.project_id=?",
                (project,))]
    out["routing"] = {"label": "replay of the diagnostic policy over retained decisions; Muse agreement is not ground truth",
                      "omits": "anchored prerequisite signal (native only): real escalation is at least this high",
                      "sets": routing_metrics(sets)}
    print(json.dumps(out, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
