# CGv2 semantic remediation — implemented

23 November 2026. Implementation commit: `340dc7a`. Audit evidence was preserved separately in `8ad9c6b`. No push, merge, release or paid inference was performed.

The implementation recovers all six omitted regression targets within the existing adaptive 39–43 classification slots per focus. It adds durable discovery deltas, source-preserving extraction contracts, bounded native diagnostics, and two explicitly versioned P4 changes. Original live records remain unchanged.

## Implemented behavior

**Candidate discovery (`cg2.discovery.2`).** Each focus claim receives round-robin semantic reservations, so lexical agreement on another claim cannot spend its quota. Strong semantic-only hits survive without shared words. Object nominations no longer occupy final claim-pair slots when classifiable claims exist. Up to eight semantic object neighbors plus bounded lexical/graph nominations offer ranked, source-backed claim expansions. The expansion takes one best available target claim per focus claim within each nominated object, under a separate 60% share of the existing budget. Remaining slots preserve per-claim lexical reservations and the original hybrid RRF order. Deduplication, endpoint orientation, per-target-object diversity, cancellation, comparison/vector ceilings and the final candidate cap remain active.

No pair names, source IDs or expected relation labels occur in the selection algorithm. The original ≤10-object exhaustive behavior remains exhaustive over eligible claim pairs. If no claim signal is rankable, object-only coverage remains incomplete rather than inventing unscored claim endpoints. Later embeddings make those opportunities eligible through freshness.

Implementation: [retrieval.rs](../../../../apps/arthur/src-tauri/src/graph_v2/retrieval.rs), [native index](../../../../apps/arthur/src-tauri/src/storage/graph_v2_index.rs). The offline harness retains the original ranker as `legacy_retrieval.rs` for reproducible comparisons.

**Append-only discovery freshness (schema 18).** A project watermark advances transactionally when object revisions/membership, claim projections or stored vectors change. Identical projection/vector writes do not advance it. The watermark is independent of worker generations and relation-review events, so discovery does not feed itself. Reading it is constant-time and requires neither source text nor vector scans.

A frozen plan stores its frontier and bounded retrieval trace. When the authorized worker drains, sources whose frozen frontier differs receive new, uniquely keyed delta records and source-job generations. The old plan payloads and provider attempt records remain intact. A mutable current cursor tracks the last planned frontier; delta provenance refuses SQL UPDATE/DELETE. Existing unordered pair ownership, permissions, compatible negative caching, successful-result reuse and unknown-attempt guards decide downstream eligibility. Scheduling a delta does not dispatch inference.

Read-only processing status exposes pending frontier work even if no source clock is dirty. This matters for late embeddings: the GUI can offer disclosure/Run before creating a delta. Neither opening Connections nor polling status queues work or authorizes a provider. New work still passes existing credential, consent, reservation, permission and finite-attempt controls.

Implementation: [schema 18](../../../../apps/arthur/src-tauri/src/storage/cg2_v18.sql), [evolution worker](../../../../apps/arthur/src-tauri/src/storage/graph_v2_evolution.rs), [authorized entry point](../../../../apps/arthur/src-tauri/src/commands/graph_v2.rs).

**Evidence and observability.** Frozen plans and processing diagnostics retain at most 256 identity/rank entries, selected admission reasons, bounded excluded candidates, per-channel ranks, RRF scores, nominated objects, object-expansion counts and frontier identity. Channel contributions can be reconstructed from the recorded ranks using the unchanged `weight/(30+rank)` rule and the default unit channel weights. No source bodies or vectors are added to retrieval traces.

P4 graph IPC exposes bounded native obligation codes: primary/direction disagreement, subject linkage, projected modality, required semantic proof/rivals and refinement compatibility. The inspector translates these into source-review explanations. Reading failures additionally record stage, candidate, selected assertion indexes, available anchor counts, byte length and response SHA-256; proof review records applicability, context completeness and competing-interpretation flags. These append to the existing protected per-project ledger. Headers, credentials and arbitrary raw response prose are excluded. Raw malformed wire content is deliberately not retained; a hash cannot reconstruct it.

Implementation: [native graph projection](../../../../apps/arthur/src-tauri/src/storage/graph_v2_app.rs), [verification obligations](../../../../apps/arthur/src-tauri/src/graph_v2/verification.rs), [provider diagnostics](../../../../apps/arthur/src-tauri/src/providers/graph_app.rs), [evidence inspector](../../../../apps/arthur/src/features/graph/ConnectionEvidence.tsx).

**P1 source preservation.** New extraction operations are `cg2.extraction.source-preserving.muse.4` and `cg2.extraction.source-preserving.luna.3`. The contract distinguishes temporal/concessive context from necessary conditions, keeps the governed action when expressing necessity, requests every independent body assertion, anchors antecedents, preserves justificatory assertions, and excludes redundant title-only pseudo-claims. Native validation refuses a newly generated claim supported only by title anchors.

Previously complete supported extractor versions remain reusable. The change does not silently re-extract, replace, reinterpret or re-embed the historical 111 claims. The existing exact unique-quotation, qualifier-containment and source-revision checks remain active. Semantic fidelity beyond these deterministic guards still requires evaluating actual future model output; prompt wording is not proof that every future extraction is correct.

**P4 policy 10.** New native policy is `cg2.evidence.10`; Muse remains `cg2.evidence.10.muse-diagnostic.1`. Historical policy 9 remains recognized and evaluated with its old conservative rules. Existing trusted historical policy 9 records retain their original trust interpretation; same-model diagnostic records do not become Trusted.

- P21/P25: observation-vs-rationale readings are compatible only for the same `supports` primary kind and direction. Required roles, exact citations, source revision, modality, subject linkage and rival exclusions must still pass. P25's retained proof can satisfy the new policy; P21 remains held because its subject is unlinked.
- P16: literal predicate-prefix agreement is no longer mandatory for two source-backed empirical reports when the independent directed refinement proof passes. Both selected claims must retain compatible modality, polarity and epistemic status, and distinct statements. The narrow report-context exception recognizes general English/Bulgarian empirical-report vocabulary; it is not a source-ID exception. A report versus a standalone capability still fails the reporting/refinement contrast regressions.
- P13: actor/modality/refinement ambiguity remains held. P18: duplicates versus extends remains a primary-kind disagreement. P19: citation failures still fail closed, with additional selector/stage/hash diagnostics.

These are acceptance-policy changes and are versioned explicitly. They do not bypass any proof obligation or verifier qualification. Pure native assessment tests can return Verified for a fully established proof; the application still publishes same-model Muse results as diagnostic Suggested. No historical relationship was upgraded by this task.

## Measured before/after retrieval

These are controlled native **base-ranker** replays over the same stored 151 vectors and 111 claims, excluding chronological incident-edge expansion. The historical 796 decisions remain a separate baseline. The provisional reference is source-backed audit material, not a human-adjudicated quality benchmark.

| Measurement | Old current-corpus replay | Remediated current-corpus replay |
|---|---:|---:|
| Selected slots across 40 focuses |1,622|1,622|
| Object-only slots consuming those budgets |561|0|
| Claim nomination instances |1,061|1,622|
| Unique claim pairs |744|1,171|
| Unique idea pairs |282|338|
| Mixed original-language claim pairs |44|137|
| Supported shortlist selected |4/14|13/14|
| Negative controls admitted |5/8|6/8|
| Admissions through object-to-claim expansion |0|791|

All six previously omitted targets are selectable: R02 consent equivalence; R03/R04 local-model pilot findings; R07 moved-source ownership evidence; R13 restart preservation evidence; R14 explicit review-route replacement. Exact endpoint IDs, revisions, channel ranks and nomination evidence are in [reference admission evidence](reference-admission-evidence.json).

R11, the already processed lineage/citation-failure case, falls outside the new **base** selection. It is retained historically. Combining the new selection with the existing796 decisions covers all 14 shortlist cases and1,251 unique claim pairs; the proposed change does not erase old observations or turn unselected historical positives into negatives.

The new selection adds 455 pairs that were absent from historical observations, while unique pair work rises 427 relative to the old current-corpus replay. These are different denominators. It converts 561 former object slots into actual source-backed claim nominations; “useful” here means classifiable, not proven true. Supported-shortlist coverage and mixed-language coverage improve, but additional negatives remain an expected cost of retrieval.

Negative controls change from `{R28,R30,R32,R33,R34}` to `{R27,R28,R31,R32,R33,R34}`. R27's meeting/plants pair and R31's trace/permission pair remain expected semantic negatives. Admission is not acceptance. The old R30 negative decision is retained even though that pair no longer appears in the new base selection. Neither retrieval coverage nor control admission is a measured classifier precision/recall rate.

Detailed counts: [before/after JSON](retrieval-before-after.json), [455 new identities](new-pair-identities.json). Full bounded traces are in the evidence archive; the repository includes the focused reference traces. Reproduce with the [offline harness](../../../../tools/cg2_semantic_audit/README.md).

## Regression and GUI verification

Validation results are recorded in [validation.json](validation.json) and the accompanying logs/archive:

- Native graph suite: 171 passed, zero failed, 18 opt-in tests ignored, including the ordinary 40-source full lifecycle/restart fixture and the late-recovery fixture.
- Additive schema 18 rollback/atomicity and immutable delta provenance.
- Exact40-source recovery: use the 40 original sources and 111 audited projections with native identity rebinding; freeze39 plans with the failed source absent; recover its three claims and four vectors (147→151); append new discovery work, preserve old plan bytes and request rows, settle, and produce no further delta on an unchanged frontier. Embeddings and semantic providers in this test are deterministic fixtures, not paid inference.
- Late-vector-only recovery: read-only processing becomes resumable without a source edit; two sources receive deltas; completed S1/S2 provider call counters do not increase; repeated embedding reconciliation produces no delta.
- P16/P25 positive proof replays, P13/P18 and invalid-citation refusals, P21 unlinked-subject refusal, wrong-direction/modality/rival failures, and existing empirical-report-versus-capability contrasts.
- Held-out coastal-survey report paraphrase and unrelated-script retrieval fixtures check that behavior is not keyed to the 40 source identities. These are deterministic algorithm/proof regressions, not fresh embedding or model-quality measurements.
- Frontend 658 tests across 50 files, TypeScript and production build; offline ranker harness 6 tests.

The ordinary debug macOS bundle was built without `cg2-ui-fixture`, under an isolated application identifier and copied SQLite profile, with no credentials. The original ArthurLabs app remained separate. Native Accessibility inspection verified40 ideas/30 links, a Suggested diagnostic inspector, revision-bound source quotations and the new Evidence review checks, plus an empty Verified filter. ScreenCaptureKit failed, so the authorized Accessibility helper supplied actual GUI state evidence. No Run button was pressed.

[GUI verification](gui-verification.json) records the final profile, binary hash and observed outcomes. AX snapshots preserve the observed interface. SQLite/project-row comparisons and SHA-256 checks prove the original live database and generation ledger are unchanged. The QA profile's zero new usage is not a restatement of the historical experiment's cost.

## Exact incremental live-validation scope — prepared, not dispatched

[The plan](live-regression-plan.json) contains exactly six new claim pairs (R02/R03/R04/R07/R13/R14) over five idea pairs and ten source documents. It supplies endpoint/revision identities and provider identities, with no expected labels in inference inputs. Execution is confined to a separately isolated native project/profile copy; original historical records remain read-only.

Use one candidate per native run, retaining Drex `drex-max-v1.1`, Muse `muse-spark-1.3-contributor`, the current S2 routing, blinded P4, native source/citation/proof validation and diagnostic qualification. Reuse the stored claims/vectors; do not call P1 or embeddings.

| Stage | Planned/maximum additional inference requests |
|---|---:|
| Drex S1 |6|
| Muse S2 |6, assuming successful S1 completion|
| P4 blind reading |0–6, only for effective positives|
| P4 proof |0–6, only for eligible independent readings|
| **Ceiling** |**24**|

Failures, abstentions or no_relation reduce actual requests; the ceiling must not authorize retries or another corpus run. Existing unknown-usage holds, reservation and cancellation rules remain active. No total dollar spend is claimed in advance of actual token accounting. Fresh explicit owner authorization is required before dispatch.

For comparison only, processing all 455 newly selected pairs would require 455 S2 decisions, approximately 152–455 S1 HTTP calls depending on native batching and per-focus boundaries, plus an unknown number of P4 calls (at most 910). That broader scope is **not** the proposed 24-request authorization.

## Remaining limits

The new ranker remains bounded; it does not make the corpus exhaustive or turn the provisional reference into gold labels. More mixed-language candidates can bring more semantic false positives, so the native gates remain essential. The empirical-report refinement exception is deliberately conservative and language-aware; it is not universal semantic equivalence. P1's new instructions have not been qualified on newly paid model outputs. Invalid raw wire prose is not archived; the diagnostics retain safe structural selectors and response identity. Additional provider costs, final grounded yield and real-model quality remain unmeasured until the separately authorized regression.
