# CGv2.5 Phase 0c — live qualification (partial; interrupted by usage limit)

Branch `codex/cg25-phase0`. All numbers here are **measured** from live provider requests, the protected provider audit, the new timing log, the native ledger and read-only watchers. Raw evidence is in `phase0c/`, and the tools are in `tools/phase0c_*.py`.

Original profiles were backed up first: 8 profiles, checksums in `.tmp/phase0c-backups-20261124/SHA256SUMS`, all `integrity_check ok`, credentials excluded. Qualification used fresh isolated profiles only. The cancelled clean-room run was not resumed. Nothing was pushed.

## 1. Provider concurrency (live ramps)

| Provider | Level | Req/s | p50 | p95 | Throttled | Notes |
|---|---:|---:|---:|---:|---:|---|
| OpenCode Muse (S2) | 1 | 0.34 | 2.6 s | 5.2 s | 0 | 32 requests |
| | 2 | 0.69 | 2.6 s | 4.0 s | 0 | fresh pairs |
| | 4 | 1.07 | 3.0 s | 7.1 s | 0 | |
| | 6 | 2.19 | 2.3 s | 3.3 s | 0 | sustained, 64 requests; 1 model InvalidCitation |
| | **8** | **2.99** | 2.5 s | 3.7 s | 0 | sustained, 64 requests |
| Drex | 1→8 burst | 1.3→7.4 | 0.7–1.1 s | ≤1.5 s | 0 | bursts fit inside the RPM window |
| | 6 sustained | 2.29 | 0.75 s | 2.0 s | 38 retried 429s | **max 121 accepted in any 60 s** = account limit of 120 RPM |
| | **3 paced (110 RPM)** | **1.84** | 1.6 s | 1.9 s | 0 | 140 requests, zero refusals |

**Selected ceilings:** OpenCode **8**, Drex **3** (paced at 110 RPM), OpenAI 4.

Ramp accounting reconciles: 320 Muse dispatches, 320 HTTP 200 responses, meter unresolved 0, 0.050 Go allowance.

**Findings fixed along the way:**

- The Drex adapter mapped **429 and 402 both to `Budget`**. Throttling was invisible, and under Phase 0b it would have left candidates unresolved. A 429 is now retried after `retry-after-ms`; once retries run out it surfaces as `ProviderRateLimit`.
- Drex sends are now paced under the account's request-per-minute window.
- My first Drex "failures" were a harness artifact: oversized fixed batches were rejected locally. The harness was corrected to batch like the runtime.

## 2. Fresh 40-idea cold runs (real app, all Phase 0 flags)

| | Run 1 (debug build) | Run 2 (release + verification fix) | Target |
|---|---:|---:|---|
| Bounded completion | 1,147.5 s | **787.1 s (13.1 min)**; first wave ~575 s + 23-source delta wave | ≤ 10 min **FAIL** (stretch 5 min fail) |
| First typed relationship | 149.5 s | **64.6 s** (relation `created_at`) | ≤ 3 min **PASS** (stretch 60 s narrowly missed) |
| Sources with complete claims | 39/40 | 40/40 | — |
| Drex / S2 / P4 / P1 / embedding requests | 623 / 398 / 115 / 40 / 41 | 679 / 438 / 149 / 40 / 40 | — |
| Peak in flight (OpenCode / Drex) | 8/8, 3/3 | 8/8, 3/3 | ceilings held |
| OpenCode / Drex utilization of ceiling | 30% / 55% | 65% / 44% | — |
| Duplicate dispatch ids, unanswered requests | 0, 0 | 0, 0 | **PASS** |
| Duplicate pair classifications / verifications | 0 / 0 | 0 / 0 | **PASS** |
| Audit vs ledger (S2, Drex) | 398=398, 623=623 | 438=438, 679=679 | **PASS** |
| Step holds settled, unresolved | 227/227, 22 µUSD | 246/246, 0 | **PASS** |
| Configured-rate cost | $0.258 | $0.294 (Drex $0.102; Go allowance 0.141) | — |
| Relations | 64 (5 grounded) | 78 (2 grounded, 1 deferred truncated) | — |

### Run 1 bottleneck (found live, fixed for run 2)

- **Cause:** after every verification, `verify_evolution_relation → semantic_report` rebuilt the whole run report. That made each job O(N²) in native work while providers sat idle (stack sample: 873 of 1,155 samples).
- **Fix:** commit `365f7bd`. Graph suite: 419 passed.

### Run 2 limiting factors

- **Job slots:** 4 slots, half reserved for extraction, so P1 finished only at 263 s.
- **Delta wave:** about 210 s of re-discovery for late-indexed partners. Its extra work: about 128 Drex, 121 S2 and 32 P4 requests.
- **Drex pacing floor:** about 370 s for roughly 680 requests.

## 3. Routing and semantics (diagnostic; Muse agreement is not ground truth)

**Run 2 routing:**

- 1,630 claim-pair decisions: 1,192 closed by the gate (73.1%), 438 sent to S2 (26.9%).
- The 438 include 122 audit samples, with 0 audited negatives turned positive by S2.
- 132 cue-word escalations, 176 low-confidence, 26 positives, 11 competing kinds.

**Against the provisional source review** (idea-pair level; not human gold):

| Case group | Run 1 | Run 2 |
|---|---|---|
| Source-supported, exact kind and direction (of 14) | 12 | 12 (R14 supersession now found; R01 and R11 other kind) |
| Owner-review, exact (of 12) | 8 | 9 |
| Negative controls correct | 6 | 6 |

- **Selective routing missed no reference relation** in either run.
- **R31 and R33 are not evaluable at idea level.** They are claim-level controls inside idea pairs that also hold positive reference relations.

**Concerns:**

- 75 of 78 relations remain Suggested-ambiguous or mismatch.
- 2 grounded.
- 9 S2 `invalid_citation` failures in run 2.

## 4. Not completed (usage limit)

- **Single-idea edit cycles: 1 of 10 started.** Edit 1 was saved through the GUI (revision 2 of "Old default review path", 22:16:41 UTC) but its Connect All run was **not executed**, so the run-2 profile has 1 queued source.
- **Run 3 not run.** The 8-job-slot release bundle is built: `cg25.pipelined_jobs`, identifier `…-r3-20261124`.
- **Not yet done:** GUI screenshots, restart verification, explicit cancellation and crash checks in the live app, and the final full regression run.

## 5. Verdict so far: **CONDITIONAL GO**

- **Met:** integrity, accounting, no duplicate dispatch, ceilings held, first relation inside 3 min.
- **Missed:** the 10-minute bounded-completion target, measured at 13.1 min.
- **Next steps:**
  1. Run 3 with 8 job slots and no half-slot extraction reservation.
  2. Fold late-partner discovery into the first wave, or index before planning when cheap.
  3. Keep Drex at 110 RPM, or move to the paid 1,200 RPM tier.
  4. Finish the edit cycles.
