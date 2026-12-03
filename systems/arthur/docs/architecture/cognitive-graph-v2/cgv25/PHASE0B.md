# CGv2.5 Phase 0b — cross-source pipeline, report

Branch `codex/cg25-phase0`.

- **No paid inference. No push, merge or release.**
- The cancelled clean-room run was not resumed.
- The CGv2 serial path remains the default and the rollback.
- Every new behaviour sits behind the per-project flag `cg25.pipelined`.

## 1. Where the "927 s between jobs" actually went

The previous report treated every second with no Muse request in flight as between-job time. Decomposing the clean-room provider audit by pipeline position shows that a large part of it was not pipeline time at all.

| Component | Seconds | Share | Evidence |
|---|---:|---:|---|
| Operator restart after the P4 v3 schema rejection (HTTP 400 at 11:48:48, resumed 11:53:32) | **283.5** | 31% | measured. Not pipeline time. |
| Two unanswered provider requests (P1 11:40:14, S2 12:08:37), each waited out at ~45 s | **90.4** | 10% | measured |
| Job boundaries: lease → discovery → run creation → **Drex S1 for the next job** → first S2 | **315.9** | 34% | measured gaps. Regression on Drex requests per job gives ~2.1–2.75 s per Drex request. |
| Indexing of 40 sources + first discovery + first job's 14 Drex requests | **31.3** | 3% | measured gap |
| Native reserve + settle between consecutive S2 requests in a run (p50 0.40 s × 362, excluding one timeout) | **~141** | 15% | measured |
| S2 → P4 and P4 → P4 native work (evidence review, recording) | **~63** | 7% | measured |
| Lease transitions between extractions | **~1** | <1% | measured (p50 0.03 s) |

**Attribution to the categories requested:**

| Category | Attributed seconds | How established |
|---|---:|---|
| Drex | **~347** (168 requests at ~2.07 s) | Measured boundary gaps. Drex requests are not timestamped, so the per-request split is derived. |
| Embeddings | inside the 31 s indexing gap | measured upper bound |
| Retrieval / discovery | inside the boundary and indexing gaps; < 1 s per job in the offline fixture | offline measurement |
| SQLite (reserve/settle) | **~141 + ~63** | measured gaps; offline benchmark below |
| Job lease transitions | **~1** | measured |
| Worker scheduling (backoff waits) | 0 observed in this run. A **latent 2 s yield backoff** exists (§3). | code + offline |
| Other barriers | operator restart 283.5; provider timeouts 90.4 | measured |

## 2. Native per-request overhead (offline instrumentation)

The new ignored diagnostic test `native_request_overhead` runs 256 requests over 128 observations (debug build, 4 KB inputs, no provider latency).

| | ms per request |
|---|---:|
| Before (reservation decoded every observation, O(N²) per run) | **70.6** |
| After (SQLite prefilter on pending rows) | **7.5** |

Real observations average about 24 KB and the app ran a debug bundle, which fits the 0.40 s measured live. The reservation is serialized through the single journal writer, so before this fix it capped S2 throughput at about 2.5 requests per second at any concurrency.

## 3. What was implemented

| Change | Purpose | Files |
|---|---|---|
| **Schema 19:** `cg2_evolution_owner` (one running job per project) → `cg2_evolution_source_owner` (one running job per source) | The exact blocking invariant for cross-source scheduling was a database partial unique index. Exclusivity now protects the source, not the project. The worker bounds concurrency. | `cg2_v19.sql`, `migrations.rs` |
| Bounded multi-lease `claim_evolution(max_running)` | At most N leases per project. Never two for one source. | `graph_v2_evolution.rs` |
| `Schedule` (one provider limiter, `max_running`, plan lock, P1 and embedding provider families) | One global provider-aware limiter shared by all jobs and stages. No per-job semaphore. | `graph_v2_concurrency.rs` |
| P1 extraction and embedding take a limiter slot | Concurrent extraction across sources, bounded by the same ceiling as S2 and P4 | `graph_v2_evolution.rs` |
| Project plan lock around impact invalidation, discovery → checkpoint, and outcome recording | Pair ownership is claimed atomically across concurrent jobs. Never held across a provider request. | `graph_v2_evolution.rs` |
| **Shared-pair owner wait** | A job whose pair is owned by a still-running job waits instead of verifying the candidate a second time. Owners always planned earlier, so waits are acyclic; 10-minute fallback. | `graph_v2_evolution.rs` |
| **Plan only against indexed partners** (pipelined only) | A partner indexed later cannot stale an in-flight plan. The quiescent discovery-frontier delta recovers it. | `graph_v2_index.rs`, `graph_v2_evolution.rs` |
| Half the job slots reserved for already-extracted sources | Discovery and classification never wait for the whole project's P1 | `graph_v2_evolution.rs` |
| `Pending` (deliberate yield after indexing) is immediately eligible in the pipeline | Removes a 2^attempt-second backoff that delayed every source's planning, including a single new idea | `graph_v2_evolution.rs` |
| **Per-step usage meters** via a tokio task-local | Each concurrent step's provider usage is attributed to its own durable hold. Reservation and settlement semantics are identical to the serial worker. | `graph_v2/app_usage.rs` |
| Pipeline driver (`drive`) with per-step holds, drain on throttle, overrun or failure, and backoff instrumentation | Reused by the app worker and the tests | `graph_v2_pipeline.rs`, `commands/graph_v2.rs` |
| **S1→S2 fallthrough fix** | **Confirmed defect:** when S1 permission was revoked (or the source went stale, or the budget ran out or overran), S2 still classified those candidates under its own grant. This is now blocked. **Kept by design:** after an unknown, timed-out or cancelled S1 attempt, S1 is never resent. A separately reserved S2 request under S2's own permission can recover the candidate, recorded with the durable `provider_failure` route. | `graph_v2_classification.rs` |
| Settled vs uncertain on stop | A response that already arrived is settled with real usage. Only outstanding requests become uncertain. | `graph_v2_classification_runtime.rs` |

**Enable (local diagnostic profile only):**

```json
"cg25": {"pipelined": true, "selective_negative_diagnostic": true}
```

`pipelined` implies the Phase 0a limiter: drex 6, opencode 4, openai 4, and 4 concurrent source jobs.

### Dependency barriers reviewed

| Question | Answer after Phase 0b |
|---|---|
| Can embedding begin immediately after a source's extraction? | **Yes.** It is that source's next job, gated only by the shared OpenAI slot. |
| Can discovery begin when sufficient indexed data exists? | **Yes** (pipelined), against partners already indexed. Later partners are recovered by one quiescent frontier delta wave. |
| Can Drex batches span independent source jobs? | **Concurrently, yes:** different jobs' Drex requests share the Drex ceiling. A single wire batch still holds pairs from one run. Cross-run wire batching would need one request to settle into several runs' ledgers, a larger ledger change deferred to Phase 1. |
| Can Muse process escalations while Drex continues on other candidates? | **Yes, across sources.** Within one run, S1 still finishes before S2 begins: routing needs every S1 answer of that run. |
| Can P4 continue independently of source classification? | **Yes:** streaming verification (Phase 0a) inside a job, and other jobs proceed in parallel. |
| Can completed relationships publish without waiting for unrelated jobs? | **Yes.** Each verification persists through the fenced path immediately. |

## 4. Validation (offline only)

| Suite | Result |
|---|---|
| Graph, migration and schema-version suites (filtered run) | see §4.1 |
| Phase 0b scenario tests | 4 passed |
| Phase 0/0b classification concurrency tests | 15 passed |
| Schema 19 migration (atomic under fault, index semantics) | passed |
| Step-meter attribution | passed |

**Phase 0b scenarios** (12-idea EN/BG fixture, slow fake providers, logical clock):

- **Equivalence:**
  - the published graph is identical between the serial and pipelined drivers;
  - paid S1/S2 volume is identical (14 / 14);
  - no unordered claim pair is classified twice, and no candidate is verified twice, although concurrent jobs did nominate the same pairs (`shared > 0` asserted).
- **Concurrency:**
  - P1 overlapped at its ceiling (2);
  - the shared S1/S2 ceiling was reached and never exceeded (3);
  - up to 7–8 requests were in flight across providers, from up to 4 running jobs.
- **Accounting:** step meters account for every request (metered = 7 × calls). The shared meter stays at zero. No unresolved usage remains after settled steps.
- **Progressive publication:** the first relation is published while sources remain queued or running. Its timing varies with test scheduling noise (0.7–1.5 s pipelined vs 1.0–2.8 s serial), so no latency gain is claimed from the fixture.
- **Frontier convergence:**
  - one delta wave (11 delta jobs for 12 sources);
  - zero additional paid requests;
  - quiescent afterwards (no further deltas, no queued work).
- **Late extraction and late embedding:** one source fails its first extraction and another is indexed 400 ms late. The final graph equals the reference.
- **Cancellation mid-pipeline:** every lease ends non-running. Resume dispatches nothing twice.
- **Crash** (driver dropped with leases and requests outstanding): `recover_evolution` reopens the leases. Recovery dispatches nothing twice and publishes only expected relations.
- **Stale revision:** a source edited mid-pipeline never publishes a relation from its superseded revision.
- **Revocation across jobs:** revoking one job's permissions halts only that job, with no S2 fallthrough. The other job completes under the same shared ceiling.

### 4.1 Full-suite status

First full run: 515 passed, 4 failed.

- **Three failures were pre-existing tripwires.** At base commit `12ac71b` they expected 17 migration steps while 18 already existed. They now derive from `SCHEMA_VERSION`.
- **One was a genuine regression from an over-broad first fallthrough fix.** It also blocked the designed S2 recovery after an unknown S1 attempt, and was narrowed as described above.

Final rerun: **519 passed, 0 failed, 29 ignored** (opt-in live/diagnostic).

## 5. Latency projections (offline replay of measured clean-room durations)

`tools/phase0b_replay.py` → `phase0b-replay.json`.

- **Scope:** the clean-room run was cancelled with 11 of 40 sources classified. **None of these figures is a completed 40-idea benchmark.**
- **Labels:** A is measured; everything else is a projection from measured request durations plus the stated derived and assumed constants.
- **Constants:** Drex 2.07 s per request (derived), native 0.39 s → 0.04 s per request (measured → derived), embedding 0.5 s (assumed), 1 s per job fixed native (assumed), reasoner 12 s (assumed).

| Scenario | Bounded completion | First typed relation | Max concurrent requests | OpenCode utilization | Expensive calls |
|---|---:|---:|---:|---:|---|
| **A** original serial (measured, cancelled, partial) | 3,538 s | 1,083 s (first P4 dispatch) | 1 | — | 373 S2 + 36 P4 |
| A′ serial replay without operator restart and timeouts (model calibration: measured equivalent ≈ 3,164 s) | 2,971 s | 760 s | 2 | 0.88 | 373 S2 + 36 P4 |
| **B** Phase 0a in-job concurrency | 1,154 s | 561 s | 6 | 0.57 | 373 S2 + 36 P4 |
| **C** B + diagnostic selective routing | 808 s | 519 s | 6 | 0.39 | 89 S2 + 36 P4 |
| **D** C + concurrent extraction + reservation prefilter | 451 s | 161 s | 6 | 0.69 | 89 S2 + 36 P4 |
| **E** D + cross-source pipeline (4 jobs) | **334 s** | **147 s** | 12 | **0.93** | 89 S2 + 36 P4 |
| **F** CGv2.5 core, no mandatory P1, reasoner per focus idea | 72 s | 20 s | 10 | 0.46 (Drex 0.81) | 11 reasoner |

**Critical path after Phase 0b (E):**

- OpenCode capacity is saturated (93%) by P1 + S2 + P4 sharing the unqualified ceiling of 4.
- P1 alone occupies the pool for the first ~126 s, which delays the first relation.
- Raising the OpenCode ceiling, or removing P1 from the critical path (F), are the remaining big levers.

**Queue waiting:** reported per provider in the JSON as request-seconds spent waiting for a slot.

**Additional discovery from late indexing:** one O(N) delta wave of native rediscovery, with zero paid requests in the fixture.

## 6. Selective routing on retained decisions (diagnostic; Muse agreement is not ground truth)

| Decision set | S1 decisions | Closed without S2 | Sent to S2 | Cue-trigger share | S2-positive among closed (not truth) |
|---|---:|---:|---:|---:|---:|
| Clean-room partial | 403 | 78.2% | 21.8% | 7.4% | 2 |
| Muse original + incremental | 1,289 | 69.4% | 30.6% | 10.2% | 4 |
| Luna project | 782 | 67.0% | 33.0% | 20.6% | 2 |

- **Escalation reasons:** low confidence, positives, cue words, competing kinds and uncertainty markers. Per-set counts are in the JSON.
- **Lower bound only:** the Python mirror omits the native anchored-prerequisite signal, so real escalation is at least this high.
- **Disagreements are not misses:** 4 of the 1,289 closed Muse-project negatives were promoted by Muse. The audit showed that Muse promotions at high Drex confidence were all unsupported. Closed negatives remain labeled S1-closed and audit-sampled.

## 7. Remaining bottlenecks

1. **OpenCode ceiling (4)** is now the binding resource (93% projected utilization). It must be measured live (§8).
2. **P1 on the critical path:** extraction competes with S2/P4 for the same OpenCode slots. CGv2.5 Phase 1 removes it from the critical path (F).
3. **Within-run S1 → S2 ordering:** all of a run's S1 answers precede its S2. Splitting runs per partner batch would let Muse start earlier.
4. **Drex wire batches are per run.** Cross-run batching needs multi-run settlement (Phase 1).
5. **Retry backoff** for genuine Deferred/Partial outcomes remains (2–8 s). It is now instrumented (`backoff_wait_ms`).
6. **Rollback limit:** Schema 19 cannot be opened by an older binary (it refuses newer schemas). Flag-level rollback works on the new binary. A binary downgrade needs a backup made before migration.

## 8. Live concurrency qualification plan (owner authorization required)

**Preconditions:**

- a fresh diagnostic profile, copied from no live profile;
- 40-idea authentic corpus;
- `cg25.pipelined = true`, `selective_negative_diagnostic = true`;
- owner-set spending cap;
- provider audit enabled;
- no other analysis running.

1. **Ramp OpenCode** at 1 → 2 → 4 → 6 concurrent requests on S2-only replays of 50 frozen pairs each. Stop at the first 429, quota or latency inflation above 1.5× the p95 at concurrency 1. Record p50/p95/max and throttles per step.
2. **Ramp Drex** at 2 → 6 → 8 on 50 frozen S1 batches. Same stop rules.
3. **One full cold run** at the highest qualified ceilings. Measure time to first typed relation, time to bounded completion, per-stage busy and wait, maximum concurrency, throttles, delta jobs and paid requests by class.
4. **Ten edit cycles** (single-idea edits, EN and BG): time to first updated relation and to settled state.
5. **Reconciliation:** provider audit vs native ledger vs step holds must match exactly. Unknown attempts are listed individually.

**Acceptance:**

- zero throttle failures at the chosen ceilings;
- zero duplicate dispatch;
- ledger reconciliation exact;
- cold 40-idea run ≤ 10 min, first typed relation ≤ 3 min;
- single-idea edit ≤ 60 s;
- the graph contains no relation absent from a serial reference run on the same frozen extractions.
