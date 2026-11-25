# CGv2.5 Phase 1a — scoped discovery and streaming classification

Branch `codex/cg25-phase1` (from the Phase 0 baseline `0d282b2`). Offline only: no live inference. The legacy paths remain the default; Phase 1a is enabled per project with `cg25.scoped_discovery` and `cg25.streaming`.

## What changed

| Area | Before | After |
|---|---|---|
| Discovery after a change | One project-wide frontier: any vector change re-queued every planned source (38–39 delta jobs per single-idea edit in Phase 0c) | **Affected neighborhood**: only planned sources that the change can actually affect are re-queued |
| Within-run classification | S2 started only after every Drex batch of the run | **S2 starts as soon as an eligible S1 answer exists**; both lanes share the global provider limiter |

## Scoped discovery (`storage/graph_v25_scoped.rs`)

Each source records a `ScopedPlan` (`cg25.scoped.1`) in its persisted plan:

- its **relevance floor**: the weakest dense similarity among its selected partners;
- whether its candidate budget was **bounded**;
- the partner revisions it planned against;
- the project sources that were **not yet indexed** when it planned.

When source X plans after a change, a planned neighbor Y is re-queued only if all of these hold:

1. Y is **not** in X's own new partner set. X's plan already evaluates every pair it nominates.
2. Y has not already planned against X's current revision.
3. One of the following:
   - **late partner**: X was unindexed when Y planned (exact; covers the cold-start race);
   - **newly relevant**: X's new vectors clear Y's admission threshold (its floor when bounded, otherwise min(floor, 0.35)), or content-token Jaccard ≥ 0.20 (lexical and relation-cue channel; language-agnostic);
   - **removed partner**: Y planned against an older X and Y's budget was bounded, so a new partner can enter.

**Edge cases:**

- Already-queued sources coalesce: the delta row is recorded, and there is no second generation bump.
- More than 16 affected sources: the highest-scoring 16 are queued, and one **bounded reconciliation** (the legacy project-wide pass) is requested for quiescence in `cg25_reconcile`.

**Guarantees kept:**

- Source revisions and permissions are unchanged. Only fully indexed sources are considered.
- Edges incident to X are still invalidated by X's own job.
- Unordered pair ownership, reservations, cancellation, fencing and unknown-attempt rules are untouched.

## Streaming classification (`graph_v2_classification_runtime.rs`)

- `execute_streaming` runs S1 and S2 as concurrent lanes.
- `reserve_semantic_work_streaming(require_s1)` lets S2 reserve only candidates whose S1 answer settled and escalated, or recorded a failure. S2 never runs ahead of its own S1.
- Without streaming, the same lane executor keeps the historical sequential order.

## Cross-source Drex batching (investigated, not implemented)

- **Why it isn't a one-line change.** Drex requests are run-scoped: `cg2_semantic_requests.run_id` and the attempt pointers make one request settle into one run's ledger. Cross-run batching needs a request↔run join table, plus a per-run split of usage and failures at settlement. That is a ledger redesign, not a scheduling change.
- **Where the Drex savings come from instead.** Phase 1b/1c select at most 2 segment pairs per escalation candidate idea pair (instead of every claim pair), and scoped discovery removes the delta wave. Together they cut Drex requests more than cross-run packing would.
- **Bigger batches within a run.** Phase 2A chose 3 pairs and a 24 KB body, while Drex allows 512 questions and 4 MB. A larger batch would cut requests further, but its classification effect is unmeasured, so it is listed for the qualification campaign.

## Storage

**Schema 20** (additive; no CGv2 table changes):

- `cg25_reconcile`
- `cg25_idea_pairs`
- `cg25_reasoner_requests`
- `cg25_relations`
- `cg25_relation_history` (immutable)

The 1c/1d tables are created now, so Phase 1 needs one migration.

## Tests (offline)

| Test | Result |
|---|---|
| Streaming: S2 starts before the slow last Drex batch ends; S2 never precedes its own S1; same verdicts, accounting and request counts as sequential | pass |
| Scoped cold start: same published graph as project-wide discovery | pass (legacy 11 delta jobs → scoped **0**; S1 14 = 14) |
| Unrelated single-idea edit | legacy **11** delta jobs → scoped **0**; same paid work (S1 2, S2 2) |
| Edit that makes a neighbor newly relevant: same graph as project-wide rediscovery | pass |
| Context change invalidates the previously valid relation (marked stale, not republished) | pass |
| Admission and lexical unit tests | pass |
| Graph, migration, schema, sync and security suites | **528 passed, 0 failed, 30 ignored** |

**Fixture caveat.** The fixture uses a bag-of-words embedder. Real-embedding behavior of the relevance floor (threshold 0.35, Jaccard 0.20) is a qualification-campaign measurement. The reconciliation path guarantees completeness when the neighborhood overflows.
