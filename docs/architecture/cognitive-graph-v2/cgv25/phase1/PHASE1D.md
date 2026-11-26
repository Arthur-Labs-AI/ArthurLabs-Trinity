# CGv2.5 Phase 1d: tiers, agreement and visibility (acceptance report)

## Tiers (`graph_v2/tiers.rs`, `cg25.tiers.1`)

| Tier | Meaning | Produced by |
|---|---|---|
| Related | Object-vector neighbors (cosine ≥ 0.35, top 5 per idea). No kind, no AI judgement. | Read time, from object vectors only |
| Possible | A reasoner proposal with validated exact evidence | Reasoner + native validation |
| Agreed | Possible, plus Drex independently labelled one of the **cited proposition pairs** with the same kind and direction. Contradicts, supersedes and depends_on also need a passing independent verifier. | Drex S1 vote + (high-impact) verifier |
| Confirmed | Agreed, plus a passing independent verifier | Verifier interface |

- **Agreement is not truth.** It is two independent signals concurring on the same propositions, kind and direction. The reasoner's own `scope` and `uncertainty` must also allow it: high uncertainty holds the relation at Possible.
- **Disagreements stay visible.** `agreement.drex_disagrees` lists every differing Drex label (`no_relation` included). `held_by` explains why a relation is not higher: `drex_disagrees`, `no_independent_signal`, `high_impact_verification_required`, `verifier_refutes`, `verifier_uncertain` or `reasoner_uncertain`.
- **Independent verifier.** `IndependentVerifier` is an interface only. `Schedule.verifier` defaults to `None`, and **no provider is added silently**. Without one, nothing becomes Confirmed and high-impact kinds stop at Possible.
- **Production negative bypass stays disabled.** The Drex gate still runs on the existing diagnostic routing versions. Closing a claim pair at the gate only skips reasoning about that claim pair. Every relation still needs evidence.

## Storage (schema 20, additive)

- `cg25_relations` has revision-bound endpoints, kind, direction, tier and version. The payload holds the proposal, evidence spans, agreement, request and operation.
- Every change appends to `cg25_relation_history`, which triggers make immutable.
- `stale_cg25_relations` moves relations whose endpoint revision is no longer current to `stale`, with history. It runs at job start and before reasoning.
- CGv2 tables and historical records (`cg2_claim_relations`, observations, attempts) are not modified. The legacy pipeline stays the rollback and A/B baseline: all three CGv2.5 flags off gives the historical path.

## Read projection

`CaptureStore::cg25_view` and the Tauri command `cg25_graph(project_id)` return:

- `kinds`: all seven kinds, always advertised
- `tiers`
- `related`: object-vector neighbors
- `relations`: current tiered relations, with source and target titles, exact quotes, agreement and disagreement, the competing interpretation and uncertainty

The existing GUI still reads `cg2_graph`. Rendering `cg25_graph` in the map and list is front-end work and was not done in this phase.

## Tests (all pass)

- `tiers::tests` (4):
  - agreement only on cited propositions with matching orientation
  - high-impact kinds need the verifier: no verifier, uncertain and refutes hold at Possible, supports gives Confirmed
  - disagreement is kept
  - **historical replay of the 13 CGv2 Grounded relations:** all **5 incorrect** (G07–G10, G13) and both **disputed** (G01, G02) stay Possible with `drex_disagrees`. Defensible G03–G06 and G11 reach Agreed. Defensible G12 (a supersession) waits for the verifier.
- `phase0b::drex_agreement_and_the_independent_verifier_set_tiers`:
  - When Drex agrees, extends becomes **Agreed** and contradicts is held for high-impact verification.
  - With the fixture verifier, both become **Confirmed** (2 verifier calls).
  - History is append-only.
  - The view advertises 7 kinds, both relations carry quotes, and Related includes Sync ~ Encrypted sync.
- `phase0b::reasoner_mode_publishes_…`: Drex disagreement is visible (`drex_disagrees`) on both Possible relations.

## Caveat on the historical replay

The replay assumes the reasoner proposes the historical kind. It shows that **the tier rule** keeps every known false Grounded relation out of Agreed and Confirmed. It does not show that the reasoner reads those pairs correctly. That needs the live semantic qualification.
