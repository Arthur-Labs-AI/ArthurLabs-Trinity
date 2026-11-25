# CGv2.5 final core live qualification: report

Branch `codex/cg25-phase1`. Nothing pushed, merged or released. Evidence is in this folder. Tools are `../tools/cg25_{watch,analyze,semantics}.py` and the owner-gated harnesses `graph_cg25_qual.rs` and `export_cg25_qualification`.

## Final verdict (run 2, fixed build)

**CONDITIONAL. CGv2.5 is a release candidate for its engineering core, but not for semantic production use.**

- **Engineering core (met):**
  - The full bounded 40-idea analysis completes in **113.9 s**, against Phase 0c's 724 s.
  - Related ideas appear in **1.2–1.3 s** after an edit.
  - Edits run a bounded neighborhood instead of project-wide rediscovery.
  - **Zero P1, S2 and P4 requests.**
  - Every integrity check passed: cancel, crash, restart, idle, no duplicate dispatch, durable accounting.
- **Semantics (not met):**
  - Source-supported references match Phase 0c (12 of 14 exact), and the Agreed tier is precise (6 of 7 match source-supported references; no negative-control proposition is Agreed).
  - But the reasoner missed a clear new relation (edit cycle 2). It also re-proposed a supersession after its context made it invalid (edit cycle 4, D9).
  - Owner-review references are weaker than in Phase 0c.
  - No independent verifier exists, so high-impact kinds cannot leave Possible.

**Recommendation:** ship the CGv2.5 pipeline as the default *diagnostic* graph, with Possible and Agreed labelled diagnostic and Confirmed only by the user. Before semantic production release, fix D9 (context sensitivity), re-check recall, and qualify an independent verifier.

### Run 2 (fresh profile `dev.kaloyan.arthur.cg25-qual-r2-20261125`, build `142e526`; evidence in `r2/`)

**Cold start** (`r2/cold-analysis.json`)

| Measure | Target | Run 2 | Run 1 (livelock) | Phase 0c run 3 |
|---|---|---|---|---|
| All 40 segmented | n/a | 0.5 s | 0.6 s | P1: ~131 s |
| Related ideas (cold) | n/a | 2.5 s | 2.7 s | ≥ 13 s |
| First typed relation | 15–25 s | **25.7 s** (0.7 s over) | 42.8 s | 88.4 s |
| First Agreed | n/a | 32.9 s | 43.9 s | n/a |
| Full bounded 40-idea analysis | ≤ 180 s | **113.9 s** | not reached | 724 s |
| Muse requests | 0 P1/S2/P4 | 68 reasoner; 0 P1/S2/P4 | 43 | 578 |
| Drex requests (pairs per request) | n/a | 194 (5.4) | 144 | 611 (2.4) |
| OpenAI embedding requests | n/a | 40 | 40 | 40 |
| Provider utilization | n/a | Drex 90%, Muse 45%, OpenAI 4% | 13% / 5% | n/a |
| Spend (reported, settled) | n/a | USD 0.092, 0 unresolved | USD 0.064 + 0.031 held | USD 0.27 |
| Duplicate / unanswered dispatches | 0 | 0 / 0 | 0 / 4 | 0 / 0 |
| Stale jobs | n/a | 70 | 1,091 | n/a |

- **Drex is the bottleneck (90%)**, as projected.
- The reasoner's p50 / p95 latency was 5.3 s / 12.0 s, with 1–4 partners per request. There were 0 validation rejections: 37 proposals and 146 unrelated judgements.
- Routing: 1,053 claim pairs, 725 gate-closed, 328 escalated. 69 audit samples went to the reasoner and none produced a relation.

**Semantics** (`r2/cold-semantics.json`, `r2/negative-controls-proposition-level.json`)

| Reference group | Exact kind + direction | Other kind/direction | Missed | Phase 0c run 3 (exact / other) |
|---|---|---|---|---|
| Source-supported (14) | 12 | 2 | 0 | 12 / 2 |
| Owner review / disputed (12) | 3 | 9 | 0 | 7 / 5 |

| Negative controls (8) | Idea level | Proposition level (original granularity) |
|---|---|---|
| Correct | 5 | **6** |
| False positive | 3 | **2** (R31 extends, R32 duplicates; both **Possible**, Drex disagrees) |

- **Tiers:**
  - 30 Possible and 7 Agreed. The Agreed are 4 supports and 3 duplicates, three of them EN↔BG.
  - The Agreed set matches source-supported references exactly in 6 of 7 cases: R01, R02, R03/04, R05/06, R07, R08–10. The seventh is the owner-review R19 (duplicates where the reference says extends).
  - No negative-control proposition pair is Agreed. On R31's idea pair the Agreed *supports* cites the propositions of the positive R05/R06, not the negative pair.
- **Historical incorrect Grounded (G07–G10, G13):**
  - All stay **Possible**.
  - The supersession cites the governing rules (not the historical cost observation), and the offline-demo contradiction cites the same action (opening the saved project).
  - Drex agrees on both, so they are held only by the missing high-impact verifier.
- **Multiple relations per idea pair:** 1 live instance (Isolation test → Source boundaries: Agreed *supports* plus Possible *extends*).
- **Drex vote compatibility:** 9 of 37 relations had a compatible Drex vote on a cited proposition pair (24%). 27 had a differing vote and 1 had none.
- **Systematic reasoner deviations:**
  - *derived_from* for the clean-checkout finding → template decision (R12, R23–R25).
  - *duplicates* for observation versus rule (R13, R21, R22).
  - *extends* or *supports* where owner review expected depends_on (R17, R20).

**Incremental: six predefined edit cycles** (`r2/edit-cycles.jsonl`, plan fixed in `edit-plan.json` before any run)

| # | Purpose | Related ready | First new relation | Completion | Drex / reasoner | Sources run (queued of 39 examined) | Stale invalidated | Result |
|---|---|---|---|---|---|---|---|---|
| 1 | Unrelated edit | 1.33 s | none | 10.0 s | 8 / 1 | 6 (5) | 0 | ✓ no relation |
| 2 | New relation (#40 → #23) | 1.30 s | none | 11.4 s | 8 / 1 | 5 (4) | 0 | ✗ #23 was escalated and sent; the reasoner judged it unrelated |
| 3 | Contradiction introduced | 1.24 s | 17.3 s | 17.4 s | 12 / 2 | 13 (8) | 0 | ✓ contradicts Cloud consent (Possible, high-impact) |
| 4 | Context invalidates a relation, quotation unchanged | 1.30 s | 16.3 s | 19.6 s | 15 / 3 | 13 (12) | 2 | ✗ the old supersession went stale, but the reasoner re-proposed it on the new revision from the unchanged quotation (Possible: held only by the high-impact rule; Drex agrees). **D9** |
| 5 | Bulgarian edit | 1.31 s | 20.2 s | 20.8 s | 16 / 2 | 12 (11) | 1 | ✓ extends Restart; **Agreed** supports from Тест на възстановяването |
| 6 | Revision preserving evidence | 1.32 s | 15.3 s | 20.8 s | 10 / 2 | 6 (4) | 4 | ✓ Agreed supports and duplicates re-established on the new revision; old ones stale |

- **Related ready:** under 2 s in every cycle.
- **Completion:** 10–21 s, against Phase 0c's edit p50 of 127 s.
- **Neighborhood:** 4–12 sources queued, against 38–39 in Phase 0c.
- **Embeddings:** one request per edit, with unchanged sentences reused.
- **Provider calls:** no S2 or P4 in any cycle.
- **Unchanged quotation:** the safety rule held. The relation went stale and was never Agreed or Confirmed. But the reasoner itself did not register the changed context.

**Integrity, cancel, crash, restart** (`r2/safety.jsonl`, `r2/campaign-totals.json`)

| Check | Result |
|---|---|
| Cancel during an in-flight reasoner request | ✓ The in-flight reasoner response was awaited and recorded. The next request was cancelled before dispatch (`dispatched: 0`). **No Drex request was sent after the stop took effect:** a queued request waited in pacing past the stop and was cancelled by the D2 fix. Its timing "dispatch" event is the wrapper's pre-pacing intent (observability item O1). Two requests sent before the cancel were abandoned and settled `uncertain`, with usage held and no resend. |
| `kill -9` with a reasoner request in flight | ✓ On relaunch nothing auto-started, and 0 provider records appeared in about 85 s of idle browsing. On resume the request became `uncertain`. **0 of its 4 idea pairs were resent** (they stay claimed). The queue drained. |
| Duplicate dispatch | 0 of 427 dispatch IDs. 0 of 225 idea revision pairs sent twice. 0 duplicate claim-pair classifications. |
| Restart persistence | Relations, tiers, queue and accounting were identical after the crash and after a clean quit and relaunch. |
| Durable accounting (whole profile) | USD 0.121 reported, USD 0.031 unresolved (the 4 uncertain Drex requests from the cancel test). 7 step holds (USD 0.84 reserved) left by the kill stay held, which is conservative by design. |
| Muse operations (whole profile) | Only `cg25.reasoner.muse.1` (84 dispatches): never P1, S2 or P4 |
| GUI | `r2/gui-cold-map.png` shows the completed graph. Evidence panels are in `r2/gui-evidence-cycle{3,4}-*.ax.txt`, plus the Agreed list and status dumps. After the kill, macOS placed the window in the Stage Manager strip, so later states were captured as accessibility text instead of screenshots. |

**Defects after run 2**

| ID | Defect | Status |
|---|---|---|
| D1, D2 | Livelock; post-cancel Drex send | **Fixed and live-qualified in run 2** |
| D8 | 19/40 sources shown "finished with incomplete analysis" after a complete analysis. The S1-only run counted escalations awaiting S2 and the candidate cap. | Fixed after run 2 (`ee98fe8`). Status-only; no work lost. Test catches it (2 → 0). Not re-run live. |
| D9 | The reasoner ignores changed surrounding context when the quoted sentence is unchanged (cycle 4) | Open: needs prompt/contract work (for example, mark changed context and require scope/conditions re-evaluation) plus live re-check |
| D10 | Recall miss on a clear new relation (cycle 2), and owner-review exactness 3/12 | Open: semantic |
| D3 | First typed relation 25.7 s (target 15–25 s) | Marginal: streaming S1 → reasoner within a job would help |
| D6 | Drex proposition-level coverage 24% | Open: consider targeted Drex votes on the reasoner's cited pairs |
| O1 | Drex timing "dispatch" is logged before pacing | Open: log a separate "sent" event |
| D7 | Intermittent `cancelling_reasoner_mode…` under full-suite load | Open: not reproducible |

**Independent qualification still required:**
- an independent high-impact verifier, from another model family
- human adjudication of the reference set
- a live re-check after D9 and D10 work
- D8 confirmation in a live run

---

# Run 1 (first attempt; kept for the record)

## Run 1 verdict

**Not release-candidate ready (NO-GO for RC).** The single fresh 40-idea cold run exposed a scheduler livelock (D1). After about 95 s it stopped making progress, with 16 of 40 sources never planned. I cancelled it and, as instructed, did **not** re-launch a full-corpus run. Both defects found live (D1, D2) are fixed and regression-tested offline. The fixes are **not yet live-qualified**.

What *was* demonstrated is substantive:

- No mandatory P1, S2 or same-model P4 requests.
- About 13× fewer Muse requests and about 4× fewer Drex requests per unit of work.
- Related ideas available in 2.7 s with no AI.
- Reasoner evidence that fixes the historical proposition-selection errors.
- An Agreed tier with no negative control in it.

The 180 s cold-run target, the first-relation target and all incremental targets remain **unmeasured or missed**.

## 1. Tier contract (corrected before testing)

- **Related** = embedding similarity.
- **Possible** = typed relation with validated evidence.
- **Agreed** = compatible independent signals plus native validation. Contradicts, supersedes and depends_on also need an independent verifier.
- **Confirmed** = explicit user acceptance only (`cg25_decide`).

AI signals never assign Confirmed and never overwrite a user decision. No new provider was introduced. Tests: `tiers::no_ai_signal_ever_assigns_confirmed`, `phase0b::drex_agreement_and_the_independent_verifier_set_tiers` (Confirm/Reject, decide-twice refused). Commit `8c2cccc`.

## 2. GUI integration (`8c2cccc`)

Connections renders `cg25_graph` beside legacy CGv2 edges:

- Related is faint, Possible dashed, Agreed solid, and Confirmed heavier. High uncertainty is drawn fainter.
- A tier filter shows counts.
- All seven kinds appear, and direction is shown.
- The evidence panel shows exact quotations, Drex agreement and disagreement with the held-by reason, the competing reading, uncertainty, source and target revisions, and Confirm/Reject.
- Progressive phases cover segmenting and reasoning.
- Bulgarian strings are included.
- Legacy CGv2 relations still render through their own filter.

Screenshots from the real app after restart: `gui-map-all-tiers.png`, `gui-agreed-evidence.png`, `gui-possible-high-impact.png`.

## 3. Preflight (`30d84dc`, `142e526`)

| Check | Result |
|---|---|
| Flags activate the pipeline | `cg25_flags_activate_the_full_phase1_pipeline`. The live run confirms 0 P1, 0 S2, 0 P4 dispatches. |
| Scoped discovery replaces project-wide invalidation | **Blocker fixed:** `cg2_start` ran the project-wide frontier unconditionally; it now honours only bounded reconciliation for scoped projects. Fixture: unrelated edit 11 → 0 deltas. |
| 8 suite failures | Reproduced identically on the unchanged Phase 0c baseline `0d282b2` (runtime schema-17 tripwires, pairing-QR crypto). |
| Intermittent timing test | Root cause: a 2 ms poller starved under full-suite load. Now sampled at step completion. Passed in every later full run. |
| No P1/S2/P4 in the CGv2.5 path | **Blocker fixed:** the legacy shared-pair loop could still run P4 in reasoner mode; it is now skipped. |
| Production negative bypass | Disabled; guarded by `production_confidence_first_without_a_receipt_still_escalates_every_candidate`. |
| Final suite | 1,547 passed, 8 failed (the baseline failures). One intermittent failure of `cancelling_reasoner_mode…` under full-suite load could not be reproduced (8/8 concurrent passes); it stays open. Frontend: 660 tests, plus one intermittent IdeasScreen test that also fails on the baseline. |

## 4. Drex batch qualification (`5425a37`, `drex-batch-probe.json`)

24 frozen real pairs: 8 reference positives, 4 negative controls, 4 EN-EN, 3 BG-BG, 5 cross-language. Production adapter, 110 RPM pacing, 3 concurrent.

| Batch | Requests | Complete | Decisions/s | p50 latency | Same label as batch-3 run 1 | Malformed / truncated |
|---|---|---|---|---|---|---|
| 3 | 8 | 24/24 | 5.32 | 1.49 s | (reference) | 0 |
| 3 (repeat) | 8 | 24/24 | 5.28 | 1.55 s | 22/24 | 0 |
| **6** | 4 | 24/24 | **9.67** | 1.26 s | **22/24** | 0 |
| 8 | 3 | 8/24 | n/a | n/a | 7/8 | 2 requests refused locally (body > 64 KiB); 1 succeeded 8/8 |

- Batch 6 matches the batch-3 repeat consistency. The 2 label changes are the same two unstable reference pairs in every round.
- Identity mapping and anchor validity were 100%.
- **Selected: batch 6, with a 64 KiB body cap.** Batch 8 has no documented provider contract and most bodies exceed the validated envelope.
- The live run used batch 6 for 119 of 144 requests.

## 5–6. Fresh 40-idea cold run (`cold-analysis.json`, `cold-watch.jsonl`)

Fresh isolated profile `dev.kaloyan.arthur.cg25-qual-20261125` with the raw 40 ideas, no reused state, and every Phase 1 flag on. Started through the real app (13:15:11Z). Cancelled through the GUI at 13:24:54Z.

| Milestone (from start) | Measured | Target |
|---|---|---|
| All 40 segmented | 0.6 s | n/a |
| Related ideas available (cold) | 2.7 s | < 2 s (incremental) |
| First typed relation | **42.8 s** | 15–25 s, **missed** |
| First Agreed | 43.9 s | n/a |
| Last paid response | 83 s | n/a |
| Bounded 40-idea completion | **not reached** (livelock; 24/40 sources planned) | 180 s, **missed** |

| Provider | Requests | p50 / p95 | Peak in flight / ceiling | Utilization of ceiling |
|---|---|---|---|---|
| Muse reasoner | 43 dispatched (+6 cancelled before dispatch) | 5.5 / 9.9 s | 8 / 8 | 5% |
| Drex S1 | 144 (140 answered, 4 uncertain) | 1.58 / 2.07 s | 3 / 3 | 13% |
| OpenAI embeddings | 40 (122 vectors) | 0.21 / 2.08 s | 4 / 4 | <1% |
| P1 / S2 / P4 | **0 / 0 / 0** | n/a | n/a | n/a |

Utilization is low because the livelock starved the queue, not because of provider limits.

- **Costs (reported, configured rates):** USD 0.0636, plus USD 0.0315 held for the 4 uncertain Drex requests.
- **Muse:** 117,696 in / 26,960 out tokens (Go allowance 0.0083).
- **Drex:** 1.54 M input tokens.
- **Embeddings:** 6,317 tokens.
- **Reasoner:** partners per request 1–4 (median 3). 0 validation rejections. 22 proposals and 100 unrelated partner judgements.

**Routing:**
- 812 claim pairs: 529 gate-closed, 233 escalated, 50 never classified.
- 48 audit samples were routed to the reasoner; none produced a relation.

### Comparison with Phase 0c run 3

Run 3 was a completed legacy run; this run is partial, so the ratios are against work done.

| | Phase 0c run 3 | CGv2.5 run (partial) |
|---|---|---|
| Muse requests | 578 (P1 40, S2 397, P4 141) | 43 |
| Drex requests | 611 (2.39 pairs/request) | 144 (5.5 pairs/request) |
| First typed relation | 88.4 s | 42.8 s |
| Related ideas | after P1 (≥ 13 s) | 2.7 s |
| Spend | USD 0.27 | USD 0.064 (+0.031 held) |
| Completion | 724 s | not reached |

## 7. Semantic evaluation (`cold-semantics.json`)

References are the single-assistant source review, not human gold. Drex agreement is not treated as truth.

| Reference status | Exact kind and direction | Other kind / direction | Missed (not processed: livelock or pending S1) | Correct negative | False positive |
|---|---|---|---|---|---|
| Source-supported (14) | 9 | 2 | 3 | n/a | n/a |
| Owner review / disputed (12) | 3 | 7 | 2 | n/a | n/a |
| Negative controls (8) | n/a | n/a | n/a | 6 | 2 (both **Possible** only, Drex disagrees, medium uncertainty) |

**Miss attribution:**
- Every miss was **not processed** (the livelock, or S1 still pending).
- **0** were lost to retrieval, negative routing, the reasoner or native validation.
- Among processed source-supported references: 9 of 11 exact. Phase 0c: 12 of 14.

**Agreed tier (6):**
- 4 match source-supported references exactly: the R01 bilingual duplicate (previously demoted to extends), R02, R03/R04, and R08–R10.
- 2 have no reference case:
  - Isolation test → Run ledger *supports*: weak but plausible.
  - Memory entries ↔ Кога да пазим *duplicates*: **likely wrong**, because the referents differ (memory entries versus graph links).
- No negative control is Agreed.

**Historical incorrect Grounded (G07–G10, G13):**
- None is Agreed. All are Possible.
- **Supersession** (G10/G13) now cites both governing rules ("the November decision revokes the August route" → "the August design sent every review through the larger model") instead of the historical cost observation. This matches the defensible G12. It is held for the missing high-impact verifier, although Drex agrees.
- **Offline-demo contradiction** (G07–G09) now cites the opening prohibition against the opening requirement for the same demo profile. That is the same action, not the earlier queue-versus-scope mismatch. Drex has no vote on it.

**Reasoner quality:**
- Exact quotes were 100% valid (0 rejections). Evidence was semantically relevant in every relation inspected.
- Direction was preserved, including supersession.
- No contradiction between distinct actions was published above Possible.
- **Weaknesses:**
  - *derived_from* where the references say supports/extends: 4 owner-review and 1 source-supported case on the Choosing ← Резултат pair. This is ontologically arguable.
  - *duplicates* for an observation versus a rule (Тест ↔ Restart, R13/R21/R22).
  - **No idea pair produced multiple relations**, so that capability is unexercised live.

**Proposition-level Drex compatibility:** 7 of 22 relations (32%) have a compatible Drex vote on a cited proposition pair. 14 have a differing vote and 1 has none. This low coverage limits how many relations can reach Agreed.

**Sampled Drex negatives:** 48 audit-sampled gate-closed claim pairs went to the reasoner, and 0 became relations.

## 8. Incremental qualification: NOT EXECUTED

The six predefined cycles are in `edit-plan.json`, fixed before the run. They need a completed cold run. Running them on the livelocked build would measure the defect. Running them on the fixed build would first resume the 16 unplanned sources, which is effectively a second full-corpus run. Both need your decision.

## 9. Integrity and restart

| Check | Result |
|---|---|
| Duplicate successful dispatches | 0 Muse, 0 Drex/OpenAI. 0 duplicate claim-pair classifications. Every idea revision pair sent to the reasoner once (134 pairs). |
| Cross-partner contamination | 0 validation rejections, and per-partner quote resolution is enforced. Missing batch entries count as unresolved, never as "no relation" (tested offline). |
| Citation and revision binding | All 22 published relations carry exact spans and revision IDs, shown in the GUI. |
| No recovery spending after cancellation | **Defect D2:** 3 Drex requests reserved before the cancel were sent 0.2–1.6 s after it, from the pacing queue. They settled `uncertain` and are never resent, with usage held. **Fixed:** the adapter checks the run's stop flag after pacing (`a_stop_during_pacing_cancels_without_sending`). No Muse dispatch after the cancel. |
| Durable accounting | 2,812 step holds, all settled. Reported USD 0.063552, unresolved USD 0.031460, 0 unsettled. |
| Persistence after restart | 84 Related / 16 Possible / 6 Agreed and the accounting all identical after quit and relaunch. Analysis did not auto-start. |
| Idle browsing | 0 provider records in about 2 minutes of browsing after restart. |
| Original databases | Untouched. The probe read run-3 data read-only. The qualification used only the new profile. |

## Defects

| ID | Defect | Status |
|---|---|---|
| D1 | Stale-cascade livelock: a stale job bumps its own generation, staling every plan that lists it as a partner clock. 1,109 fenced plans; about 3 steps/s with no provider work. | Fixed offline (`142e526`). Dense 40-idea/8-job fixture: cascade 40 → 0, drains, all 40 plan. **Not live-qualified.** |
| D2 | Post-cancel Drex dispatch from the pacing queue | Fixed offline (`142e526`) and tested. Not live-qualified. |
| D3 | First typed relation 42.8 s: the job's S1 lane completes before the reasoner starts, and early partners were unrelated | Open. Streaming S1 → reasoner within a job is not implemented. |
| D4 | The scoped late-partner revisits during cold start are bounded but heavy (about 3.7 stale replans per source in the fixture) | Open (no paid cost) |
| D5 | Reasoner semantic weaknesses: derived_from versus supports/extends, observation-versus-rule duplicates, no multi-relation output | Open: prompt/contract revision plus live semantic re-check |
| D6 | Proposition-level Drex coverage of 32% limits Agreed | Open: consider Drex votes on the reasoner's cited pairs (a targeted extra Drex call) |
| D7 | Intermittent `cancelling_reasoner_mode…` failure under full-suite load | Open: not reproducible (8/8) |

## Independent qualification requirements

- A live re-run on the fixed build: the cold 40-idea run to completion, the six edit cycles, cancel/kill/restart. This is the only way to measure the 180 s target, the 15–25 s first relation, incremental latency and neighborhood size.
- An independent high-impact verifier, from a different model family, before any contradicts, supersedes or depends_on can be Agreed.
- Human adjudication of the reference set, including the two unreferenced Agreed relations.
- Live evidence that multiple relations per idea pair occur and validate.

## Requested decision

Authorize **one** fresh-profile re-run on the fixed build (`142e526`): the cold 40-idea run, then the six predefined edit cycles, then cancel, kill and restart checks. It costs about as much as this run (about USD 0.1–0.2 at the measured rates). I will not start it without your approval.
