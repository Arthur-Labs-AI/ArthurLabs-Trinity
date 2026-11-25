# CGv2.5 Phase 0c — live performance qualification

Branch `codex/cg25-phase0`. Every number below is **measured** from live requests through the real Arthur Studio application or the production adapters. Sources are the protected provider audit, the timing log, the native SQLite ledger, the step-spend ledger and read-only watchers. Raw evidence is in `phase0c/`. Tools are `tools/phase0c_{watch,analyze,semantics,edit_cycles}.py` and the ignored Rust harness `graph_phase0c.rs`.

**Integrity before and after:**

- **Backups:** all 8 original profiles were backed up first (`.tmp/phase0c-backups-20261124/SHA256SUMS`; credentials excluded, `integrity_check ok`).
- **After qualification:** all 90 files still match, so no original database was opened or modified.
- **Isolation:** every live run used a fresh isolated profile.
- **Scope guards:** the cancelled clean-room run was not resumed. Nothing was pushed, merged or released. No Phase 1 changes were made.

## Verdict: **CONDITIONAL GO**

**Passed:**

- Safety and integrity: zero duplicate request ids across 4,522 logged live dispatches. Run 1: 1,217. Run-2 profile incl. edits, cancel and crash: 2,076. Run 3: 1,229. Muse ramp: 320. (Drex ramp requests were counted by the harness, not logged.)
- Ledger reconciliation exact.
- Every step hold settled, apart from the deliberate crash hold.
- Correct cancellation, crash recovery, revision and permission behavior.
- Shared ceilings held.
- First typed relationship inside 3 minutes.

**Missed:**

- Bounded 40-idea completion: best **724 s (12.1 min)** against the 10-minute target. The 5-minute stretch was not approached.
- First-relationship stretch (60 s) narrowly missed.
- Single-idea edits settle in about 2 minutes, not 2–10 s.

The remaining limits are structural Phase 1 items (§8). They are not Phase 0 scheduling defects.

## 1. Maximum sustainable concurrency (live ramps)

| Provider | Level | Requests/s | p50 | p95 | Throttles | Notes |
|---|---:|---:|---:|---:|---:|---|
| OpenCode Muse | 1 | 0.34 | 2.6 s | 5.2 s | 0 | |
| | 2 | 0.69 | 2.6 s | 4.0 s | 0 | fresh pairs |
| | 4 | 1.07 | 3.0 s | 7.1 s | 0 | |
| | 6 | 2.19 | 2.3 s | 3.3 s | 0 | sustained, 64 requests |
| | **8** | **2.99** | 2.5 s | 3.7 s | 0 | sustained, 64 requests |
| Drex | 1→8 (bursts) | 1.3→7.4 | 0.7–1.1 s | ≤1.5 s | 0 | bursts fit inside the account's 60 s window |
| | 6 sustained | 2.29 | 0.75 s | 2.0 s | 38 retried 429s | at most **121 accepted in any 60 s** = account limit of 120 RPM |
| | **3, paced at 110 RPM** | **1.84** | 1.6 s | 1.9 s | 0 | 140 requests, zero refusals |

**Selected:** OpenCode **8**, Drex **3** (paced at 110 RPM; the account is on Drex's 120 RPM tier), OpenAI 4.

**Ramp findings fixed:**

- Drex HTTP 429 and 402 were both mapped to `Budget`. A 429 is now retried after `retry-after-ms` and surfaces as `ProviderRateLimit` when retries run out.
- Drex sends are now paced under the account window.

## 2. Fresh 40-idea cold runs (real app, all Phase 0 flags)

| | Run 1 | Run 2 | Run 3 |
|---|---:|---:|---:|
| Build | debug, before verification fix | release, verification fix | release, + driver fix, 8 job slots |
| **Bounded completion** | 1,147.5 s | 787.1 s | **724.3 s** |
| **First typed relationship** (`created_at` / first seen by watcher) | 149.5 s | **64.6 s** / 69.8 s | 69.8 s / 88.4 s |
| All 40 sources extracted | (39/40) | 263 s | **131 s** |
| Delta-wave sources (late partners) | 17 | 23 | 18 |
| Drex / S2 / P4 / P1 / embedding requests | 623 / 398 / 115 / 40 / 41 | 679 / 438 / 149 / 40 / 40 | 611 / 397 / 141 / 40 / 40 |
| Peak in flight: OpenCode / Drex / all providers | 8 / 3 / 12 | 8 / 3 / 11 | 8 / 3 / 12 |
| Utilization of ceiling: OpenCode / Drex | 30% / 55% | 65% / 44% | 70% / 44% |
| Latency p50/p95: S2 | 3.1 / 10.2 s | 4.2 / 11.0 s | 5.4 / 9.9 s |
| Latency p50/p95: P4 | 5.1 / 12.3 s | 8.7 / 16.0 s | 8.6 / 14.1 s |
| Latency p50/p95: P1 | 10.1 / 20.9 s | 11.8 / 27.8 s | 12.4 / 19.0 s |
| Latency p50/p95: Drex (incl. pacing wait) | 1.6 / 10.4 s | 1.6 / 1.8 s | 1.6 / 2.1 s |
| Duplicate dispatch ids / unanswered | 0 / 0 | 0 / 0 | 0 / 0 |
| Audit = ledger (S2; Drex) | 398=398; 623=623 | 438=438; 679=679 | 397=397; 611=611 |
| Step holds settled / unresolved | 227/227 / 22 µUSD | 246/246 / 0 | 303/303 / 0 |
| Configured cost / Go allowance | $0.258 / 0.119 | $0.294 / 0.141 | $0.269 / 0.130 |
| Relations (grounded) | 64 (5) | 78 (2) | 77 (4) |

**Critical path in run 3:**

1. Extraction finishes by 131 s.
2. Per-source jobs run S1 → S2 → P4 in sequence.
3. A quiescent delta wave re-discovers 18 sources whose partners were indexed after they planned (about 125 s).

OpenCode is busy but not saturated (70%), and Drex is at 44% of its paced capacity. More job slots helped extraction a lot and the total only modestly: 787 → 724 s.

**Bugs found live and fixed during qualification:**

| Bug | Effect | Fix |
|---|---|---|
| Every verification rebuilt the full run report | O(N²) native work per job; providers idle in run 1 | `365f7bd` |
| The pipelined driver kept a stale "saturated" flag after contended empty claims | Exited with retryable work still due (seen in edit cycle 4) | `c4f1552` |
| A user-cancelled S1 attempt could later buy an S2 recovery | Violated the "no recovery spending after explicit cancel" requirement | `77a122a` |

## 3. Single-idea edit cycles (real GUI, run-2 profile)

| # | Idea (EN/BG) | Related-ready | First new typed relation | Bounded completion | Drex / S2 / P4 | Stale invalidated | Note |
|---:|---|---:|---:|---:|---|---:|---|
| 1 | Old default review path | 15.8 s | 55.0 s | 127.2 s | 39 / 46 / 8 | 7 | replacement cue |
| 2 | Laptop pilot observations | 14.3 s | 42.2 s | 65.5 s | 22 / 13 / 5 | 6 | evidence reversed |
| 3 | Cloud escalation consent | 13.8 s | 47.3 s | 161.6 s | 29 / 31 / 9 | 6 | equivalence hook |
| 4 | Proof requirement… | 12.6 s | 47.7 s | (driver exited ~70 s) | 28 / 20 / 6 | 8 | exposed the driver bug |
| 5 | Quiet hours… | 12.3 s | none (expected) | 45.3 s | 19 / 20 / 0 | 0 | unrelated edit |
| 6 | Нов маршрут за преглед | — | — | 81.8 s | 13 / 4 / 0 | 8 | Muse extraction failed native validation; blocked, not resent |
| 7 | Студен старт на демонстрацията | 14.8 s | 44.2 s | 136.8 s | 49 / 39 / 8 | 4 | conflict strengthened |
| 8 | Поддръжка на растенията | 15.6 s | none (expected) | 51.7 s | 26 / 4 / 0 | 0 | unrelated edit |
| 9 | Смяна на достъпа… | 13.8 s | 49.9 s | 137.6 s | 57 / 31 / 10 | 5 | rule refined |
| 10 | Резултат от проверките | — | — | 215.2 s | 15 / 2 / 0 | — | extraction failed validation; reconstructed from logs |

**Summary:**

- Related-ready: p50 **14.1 s**, max 15.8 s.
- First new typed relation: p50 **47.5 s**, max 55.0 s (6 of 6 cycles where a relation was expected).
- Bounded completion: p50 **127 s**, max 215 s.

**Main edit bottleneck:** every edit queued discovery deltas for **38–39 other sources**, because the frontier is project-wide. Each edit reused thousands of cached negative decisions (≈4,700 negative-cache hits per cycle) and bought no duplicate inference. Even so, those deltas are why an unrelated edit takes 45–215 s to settle.

**Extraction reliability:** Muse P1 output failed native citation validation on 2 of 10 edited revisions and on 1 of 40 sources in run 1. Each was handled safely: failed projection, no automatic resend.

## 4. Safety and integrity (live)

- **Shared ceilings across all source jobs:** OpenCode peak 8/8, Drex 3/3 in every run, with up to 8 jobs concurrent.
- **Pair ownership under concurrent nomination:** 0 duplicate unordered-pair classifications and 0 duplicate verifications in all runs.
- **No repeated successful inference:** 0 duplicate request ids in any provider audit or timing log. The run-2 profile alone has 979 Muse and 1,097 Drex/OpenAI dispatches.
- **Cancellation** (Run 08:17:07.7, Cancel 08:17:31.3 UTC):
  - 0 dispatches after Cancel;
  - the 3 Drex requests in flight settled `uncertain / cancelled`;
  - worker steps ended within 4.3 s;
  - resume bought no S2 recovery for the 9 cancelled pairs. The rule is now explicit in code.
- **Crash** (`kill -9` 14.6 s into a run, P1 extraction in flight):
  - relaunch recovered the lease (1 interrupted attempt);
  - the unknown extraction was **not resent** (`claim_extraction_attempt_already_recorded`, source blocked);
  - the killed step's USD 0.12 hold was retained;
  - resume completed.
- **Recovery after unknown S1:** still possible as a separately reserved S2 request recorded `provider_failure` (offline tests). Never after cancellation, revocation, stale source, budget or overrun.
- **Revision enforcement:** edits invalidated 0–8 stale relations per cycle. No relation from a superseded revision was published (offline stale-edit test plus live edit cycles).
- **Permission enforcement:** offline cross-job revocation tests. No live revocation was performed, to avoid editing consent mid-run.
- **No infinite frontier loops:** every cold run converged after one delta wave (17/23/18). Every edit converged.
- **Restart:**
  - run 1 relaunched: 64 relations, 1,021 requests, audit hash unchanged, no dispatch during idle browsing;
  - run 2 relaunched on the fixed build: identical before and after.
  - Screenshots: `phase0c/run1-restart-map.png`, `run1-restart-list.png`, `run1-restart-evidence.png`.
- **Migration and rollback:**
  - Schema 19 was applied only to fresh profiles.
  - Original profiles are untouched and verified.
  - Binary rollback to CGv2 requires the pre-migration backup, because older builds refuse schema 19.
  - Flag-level rollback (`cg25` absent) works on the new build.

## 5. Semantics and routing (diagnostic; Muse agreement is not ground truth)

| | Run 1 | Run 2 | Run 3 |
|---|---:|---:|---:|
| S1 claim-pair decisions | 1,466 | 1,630 | 1,463 |
| Closed by the gate | 1,068 (72.9%) | 1,192 (73.1%) | 1,066 (72.9%) |
| Sent to S2 (incl. audit) | 398 (27.1%) | 438 (26.9%) | 397 (27.1%) |
| Audit-sampled negatives / S2-positive among them | 107 / 2 | 122 / 0 | 113 / 4 |
| Cue-word escalations | 170 | 132 | 126 |
| Source-supported references, exact (of 14) | 12 | 12 | 12 |
| Owner-review references, exact (of 12) | 8 | 9 | 7 |
| Negative controls correct (evaluable at idea level) | 6/6 | 6/6 | 6/6 |
| **Reference relations missed by selective routing** | **0** | **0** | **0** |

**Caveats and concerns:**

- R31 and R33 are claim-level controls inside idea pairs that hold positives, so they are not evaluable at idea level.
- Most published relations remain Suggested-ambiguous or mismatch (grounded 2–5 per run).
- The 6 audit disagreements across runs are model disagreements, not established misses.

**Not a production semantic qualification:** these performance runs do not qualify semantics for production. The gate stays diagnostic, and the production bypass stays disabled.

## 6. Actual additional cost (all Phase 0c live work)

| Work | Configured cost | OpenCode Go allowance |
|---|---:|---:|
| Provider ramps | $0.176 | 0.050 |
| Run 1 | $0.258 | 0.119 |
| Run 2 + 10 edits + cancel + crash | $0.449 (+$0.059 unresolved held, +$0.12 crash hold) | 0.226 |
| Run 3 | $0.269 | 0.130 |
| **Total** | **≈ $1.15** (+ $0.18 conservatively held) | **0.526** |

Configured cost prices provider-reported tokens. Drex is billed in cash at $0.03 per million input tokens. OpenCode Go reports $0 cash against the allowance.

## 7. Regression

- **Final suite** (graph, migration, schema, sync and security filters): **521 passed, 0 failed, 30 ignored** (opt-in live and diagnostic).
- **New tests during 0c:**
  - Drex 429 retry and pacing;
  - step-meter attribution;
  - cancellation recovery blocking;
  - driver behavior covered by the pipeline scenario tests.

## 8. Remaining bottlenecks and recommended next steps (CGv2.5 core)

1. **Within-job stage serialization** (S1 → S2 → P4 per run). Split runs per partner batch, so Muse starts as soon as the first Drex answers exist. This is the largest remaining lever for the 10-minute target.
2. **Late-partner delta wave** (about 2 min per cold run) and the **project-wide frontier** (38–39 delta jobs per single-idea edit). Scope frontiers to affected neighborhoods. This is the main barrier for the 2–10 s edit target.
3. **Drex account tier:** 120 RPM caps Drex at about 1.8 requests/s. The paid tier (1,200 RPM, 16 in flight) would remove this ceiling.
4. **P1 extraction reliability:** 3 citation-validation failures in 50 live extractions. Validate quote repair before persisting, or remove P1 from the critical path (CGv2.5 SPEC §4.2).
5. **Reasoner consolidation** (SPEC §4.5): one call per focus idea instead of S2 + P4 reading + proof cuts OpenCode load roughly 3×.

Phase 0 is complete as an engineering baseline. Proceed to CGv2.5 core with items 1 and 2 first.
