# CGv2.5 Phase 0a — implementation report

Branch `codex/cg25-phase0`, created from `12ac71b`. **No paid inference was dispatched.** The cancelled clean-room run was not resumed. Historical evidence and all CGv2 paths are preserved. Every new behaviour is off unless the owner enables it per project.

## What changed

| Area | Change | Files |
|---|---|---|
| Provider-aware limiter | `ProviderLimiter` holds one semaphore per provider family, shared by every stage of a worker. `serial()` (default) and `phase0()` (drex 6, opencode 4, openai 4, others 1). `TaskSet` and `join2` drive borrowed futures with no new dependency. | `src/graph_v2_concurrency.rs` |
| Concurrent stage executor | `execute_stages_with` keeps up to the provider ceiling in flight. Permit before durable reservation. Each response is settled through the unchanged `finish_semantic_work`. Halting failures stop new dispatch and drain in-flight work. The old `execute` / `execute_stages` wrap it with the serial limiter, so all existing callers and tests run the new code at concurrency 1. | `src/graph_v2_classification_runtime.rs` |
| In-flight exclusion | `reserve_semantic_work_excluding` skips candidates whose request is in flight *in this executor*. Any other unsettled attempt, including one left by a crash, is still `UnknownAttempt` and never resent. | `src/storage/graph_v2_classification.rs` |
| Progressive publication | `run_evolution` drives classification and `stream_verification` together. Settled positives are verified and persisted as soon as they settle, sharing the provider ceiling. Outcomes are recorded afterwards in the original candidate order. `step_evolution` stays serial. `step_evolution_with` takes the limiter. | `src/storage/graph_v2_evolution.rs` |
| Diagnostic selective-negative routing | New version `cg25.selective-negative.diagnostic.1.app-muse`. Fixed threshold `p(no_relation) ≥ 0.90`. Mandatory escalation for positives, low or missing scores, competing kinds, uncertainty markers, prerequisite signals, a bilingual cue lexicon and untrusted sources. Stratified deterministic audit (routine 5%; mixed-language, near-threshold and single-channel 20%). Audited negatives go to S2 as diagnostic comparisons. | `src/graph_v2/classification.rs` |
| Muse-diagnostic identity | `muse_diagnostic_routing()` treats both Muse app policies as one family for verifier policy, pair identity, reservation sizing and overrun detection. | classification, verification, evolution, app storage |
| Owner flags | Optional per-project `cg25: {concurrency, selective_negative_diagnostic}` in `graph-diagnostic-config.json`. Absent means the historical serial path. Unknown keys are rejected. Selective routing applies only to the Muse composition. | `src/commands/graph_v2.rs` |

**Production bypass:**

- The receipt-based `cg2.drex.confidence-first.1` path is untouched. Without a qualified receipt it still escalates every candidate (test `production_confidence_first_without_a_receipt_still_escalates_every_candidate`).
- Selective routing never closes a positive.
- Closed negatives keep their audit-sample provenance.

## Enabling it (owner action; local diagnostic profile only)

```json
{"version":1,"projects":{"<project-id>":{"language_provider":"opencode","unlimited":false,
  "cg25":{"concurrency":true,"selective_negative_diagnostic":true}}}}
```

## Validation

| Check | Result |
|---|---|
| New Phase 0 tests (limiter, task set, executor, recovery, routing, flags, evolution equivalence) | 13 passed |
| Full `graph`-filtered library suite after the change | **406 passed, 0 failed, 26 ignored** (opt-in live/diagnostic); the flags test was added afterwards and passed separately |
| Standalone `cognitive_graph_bench` example (compiles `graph_v2` without the app) | builds |

**Fault injection and equivalence tests:**

- `concurrent_dispatch_matches_serial_outcomes_and_respects_the_provider_ceiling`: identical verdicts, request counts and charged µUSD. Peak in flight ≥ 2 and ≤ ceiling.
- `cancellation_with_requests_in_flight_settles_each_once_and_never_resends`: stop with 4 hanging requests in flight. Exactly 4 dispatched, all settled `Cancelled`. A later run dispatches only the remaining candidates, and no candidate has two S1 requests.
- `crash_with_unsettled_reservations_is_not_resent_by_a_concurrent_restart`: two reservations made, then the store is reopened. The concurrent restart never sends those candidates.
- `revocation_during_concurrent_flight_discards_results_and_halts_dispatch`: revocation during flight. No dispatch after it, and every result is discarded with `Permission`.
- `selective_negative_route_closes_only_confident_uncued_negatives`, `selective_run_sends_only_escalated_candidates_to_s2`: S2 calls equal the escalated count. Closed negatives skip S2 and carry audit provenance. EN and BG cues escalate. Mixed-language stratum.
- `phase0_concurrent_streaming_worker_publishes_the_same_graph_as_serial`: an end-to-end evolution worker on an 8-idea EN/BG fixture. The published graph and request volume are identical between serial and concurrent + streaming.

**Offline latency replay** (`tools/phase0_latency_replay.py`, output `phase0-latency-replay.json`, measured clean-room durations, projections only):

| Ceiling k | Selective | S2 requests | Projected wall | Muse time |
|---:|---|---:|---:|---:|
| 1 (measured) | no | 373 | 59 min | 43.5 min |
| 4 | no | 373 | 33 min | 17.5 min |
| 4 | yes | 83 | 27 min | 11.8 min |
| 6 | yes | 83 | 26 min | 10.8 min |

**The floor after Phase 0a is ~23.5 min of serial non-reasoning work:** the P1 barrier (483 s) plus between-job time (927 s). Phase 0b targets P1 first, at a projected ~126 s with k = 4.

## Limits and open risks

- **Provider limits untested live.** OpenCode Go has not been driven above one concurrent request. The ceilings are conservative defaults, not qualified limits.
- **Selective routing is unqualified.** The threshold and cue lexicon are fixed exploratory choices. The 22% S2 retention figure comes from a partial clean-room replay. It is not a risk or recall measurement.
- **Polling cost under concurrency.** Each in-flight request polls source and permission currency every 50 ms. At 6 in flight that is ~120 short SQLite reads per second. Acceptable locally. Revisit if contention appears.
- **Pre-existing S2 fallthrough.** When an S1 attempt is unknown or permission-failed, the candidate stays S2-eligible, as before. Phase 0 does not change this. It is noted for Phase 1 routing cleanup.
- **Uncommitted test exporter left out.** `verification_correctness_tests.rs` (the read-only exporter left uncommitted earlier) and the untracked `cleanroom-paused-2026-11-24/` evidence were not touched and are not part of this branch's commits.
