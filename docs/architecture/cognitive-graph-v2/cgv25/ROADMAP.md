# CGv2.5 phased roadmap

Every phase is flag-gated and versioned. CGv2 behaviour remains the default until a phase's gate passes and the owner enables it. No phase rewrites historical records.

The December 4 cut-off covers **Phase 0a and Phase 0b (both implemented on `codex/cg25-phase0`)** and **Phase 0c live qualification**, which needs owner authorization. Everything after that is post-competition.

```mermaid
gantt
  dateFormat YYYY-MM-DD
  title CGv2.5 roadmap (indicative)
  section Before Dec 4
  Phase 0a scheduler + selective routing (done)  :done, p0a, 2026-11-24, 1d
  Phase 0b cross-source pipeline (done)          :done, p0b, 2026-11-24, 1d
  Phase 0c live qualification (owner-authorized)  :p0q, 2026-11-26, 3d
  section After
  Benchmark build (two reviewers)                 :bm, 2026-12-05, 21d
  Phase 1 reasoner + validator + tiers            :p1, 2026-12-05, 25d
  Phase 2 cross-family check + production gate    :p2, after p1, 20d
  Phase 3 segments-only default, local models     :p3, after p2, 60d
```

## Phase 0a — scheduler and diagnostic routing (implemented)

**Delivered** (details in [PHASE0.md](PHASE0.md)):

- provider-aware concurrency inside a job;
- streaming verification and publication;
- versioned diagnostic selective-negative routing behind a per-project flag, with mandatory escalation and stratified audit;
- the production bypass stays disabled.

**Removes:** the serial per-request loop.

**Gate (passed offline):**

- serial and concurrent runs produce identical outcomes, accounting and published graphs;
- the ceiling is respected;
- cancellation, revocation and crash leave no resend;
- the production route still escalates without a receipt;
- the full graph suite passes.

**Projected effect** (offline replay of measured clean-room latencies): 59 min → ~33 min with concurrency 4, → ~27 min adding diagnostic selective routing. **This is not enough for the product target.** The remaining floor is the serial P1 barrier (483 s) plus serial between-job native time (927 s, including Drex, embedding and SQLite work).

## Phase 0b — cross-source pipeline (implemented; details in [PHASE0B.md](PHASE0B.md))

**Delivered** behind `cg25.pipelined`:

- schema 19 (source-level lease exclusivity) and a bounded multi-lease scheduler;
- one global provider limiter shared by P1, embedding, S1, S2 and P4 across up to 4 source jobs;
- concurrent P1 extraction;
- planning against indexed partners only, with late partners recovered by one quiescent frontier delta wave;
- a shared-pair owner wait;
- per-step usage meters, the reservation prefilter (70.6 → 7.5 ms per request offline), immediate post-index yield;
- the S1→S2 fallthrough fix and settled-vs-uncertain cancellation.

**Removes:**

- the project-wide single-lease invariant (the serial path keeps it in code as rollback);
- the global extraction barrier in pipelined mode;
- O(N²) reservation decoding.

**Gate (passed offline):**

- identical published graph and paid volume vs serial;
- zero duplicate dispatch under pair contention;
- shared ceilings respected;
- cancellation, crash, stale-revision, late-extraction, late-embedding and cross-job revocation tests;
- frontier convergence.

**Projected effect** (replay of the cancelled partial clean-room workload): 2,971 s serial → **334 s**, first typed relation 760 s → 147 s. OpenCode at the unqualified ceiling of 4 becomes the binding resource (93%).

## Phase 0c — live qualification (owner-authorized; before Dec 4 if approved)

- Run the concurrency ramp and qualification plan in PHASE0B.md §8.
- The resulting ceilings replace the conservative defaults.
- Gate: PHASE0B.md §8 acceptance criteria.

## Phase 1 — CGv2.5 core (≈ 4 weeks after Dec 4)

1. Reasoner operation `cg25.reasoner.1`: per focus idea, full sources once, structured relations with quotes, scope, rival and confidence. The old S2/P4 path stays selectable for A/B.
2. Native validator with about six rules (SPEC §4.6). The rules being demoted remain as explanation metadata.
3. Tiers and votes (additive migration). Historical rows project to Possible. The UI keeps all seven kinds visible.
4. Deterministic segmentation plus cue channels. **P1 continues as an experimental retrieval channel.**
5. Cross-run Drex wire batching (multi-run settlement) and per-partner run splitting, so Muse starts before a run's S1 completes.
6. **Benchmark (in parallel; owner reviewers):**
   - ≥ 450 positives across 7 kinds × EN/BG/EN↔BG;
   - ≥ 400 hard negatives and ≥ 400 representative negatives;
   - ≥ 80 abstain cases;
   - family-disjoint fit/validation/test splits, frozen before tuning.

**Removes:** universal S2, same-model P4 as an acceptance gate, three blocking lexical rules.

**Gate:**

- Agreed precision within 3 points of 95%;
- end-to-end recall reported (target trajectory toward 85%);
- direction accuracy on Agreed within 3 points of 95%;
- 40-idea cold run ≤ 5 min, first relation ≤ 90 s;
- single new idea, typed relation ≤ 30 s.

## Phase 2 — independence and production gate (≈ 3 weeks)

1. Cross-family check for high-impact kinds, with its own measured precision and recall. It is a signal, not an oracle.
2. Production negative gate via Learn-then-Test: Gate A (conditional risk ≤ 3%) **and** Gate B (recall cost ≤ 2 points overall, ≤ 3 per kind and language).
3. Audit routed to a different family. Monthly human slice.

**Gate:** Gates A and B certified on validation and reported on test. High-impact Agreed precision ≥ 98% point estimate, with coverage reported.

## Phase 3 — simplification and local options (≈ 2–3 months)

1. **Retire P1 from the default path** only if segment retrieval meets SPEC §4.2.
2. Local multilingual embedding and reranker evaluation.
3. Distilled local specialist, trained on adjudicated and user-confirmed data, introduced first as a third vote.

**Gate:** lower-bound versions of the SPEC §8 objectives where sample sizes allow.

## Dependencies and owner decisions still open

- OpenCode Go concurrency limits (measured during Phase 0 live qualification).
- Reviewer time for the benchmark (~25–40 hours per reviewer).
- Choice of the cross-family provider, or local NLI only (consent and disclosure change).
- Authorization for the Phase 0 live qualification run. No paid inference has been dispatched for Phase 0.
