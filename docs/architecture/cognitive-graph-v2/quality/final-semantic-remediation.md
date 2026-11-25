# P6-A final semantic remediation

**P6-B readiness is NO-GO for trusted UI integration.** The v3 policy blocks the saved false acceptance in 41 and holds the saved negative in 17 for review. Live behavior under the revised contract remains unmeasured. The prior authorization covered one completed run. No provider requests were made for this remediation.

## Offline findings

| Saved scenario | Finding | Current result under offline replay |
|---|---|---|
| 41 | Both classifiers had accepted an extension between a five-trial outcome report and a separate stopping-distance assertion. Their citations grounded both claims but did not establish propositional refinement. | **Suggested / AmbiguousPrimary**, even if the original agreement is given structurally matching refinement roles. An anchored experimental reporting frame on one side and a standalone proposition on the other blocks automatic verification as `extends`. |
| 17 | The server rejects signed reports without an installed root certificate. S2 cited the sources and returned no relation. Citation validity alone did not resolve prerequisite necessity. | **Deferred / DependencyReviewRequired**. The original negative cannot close the pair. No dependency is inferred from the deterministic signal. |
| 26 | The saved extraction separates the filter replacement decision from the measured premise and retains the applicable source context. The old invalid-citation category is available. The rejected response body and its exact failure are unavailable. | A correctly indexed offline response over the same saved assertion, context and premise is admissible. Invalid, mismatched and incomplete citations are Deferred with a typed reason. The fixture does not establish that a live verifier will emit those citations. |

The original four-arm replay still identifies the 12 draft-mismatched Verified decisions. The six deterministic applicability/direction vetoes remain. The archived response contract cannot requalify an edge under v3. The 41 empirical-role gate also holds the saved erroneous verdict even with matching new role fields. Cross-language direction errors and the historical inference-to-duplicate error still depend on an accurate, independently qualified semantic assessment. The original measured runs and all corpora are preserved.

## Contract changes

- The ontology distinguishes a material refinement of the same proposition from a distinct observation that supplies justification. P4 receives the selected claims, source revisions and separate indices for assertion and context spans. Its strict response includes independent roles for both endpoints and an explicit comparison. Verification requires compatible roles, the right direction, a supported contrast, applicable scope and grounded citations. Ambiguity is Suggested. Valid extensions of an empirical report itself remain admissible.
- P3 reviews explicit prerequisite wording, including negated forms in Bulgarian and English. It uses anchored clauses and matches the prerequisite endpoint or the direction of a prior dependency hypothesis. The guard distinguishes necessary wording from ordinary sufficient triggers and rejects matching a requirement about a different scope as evidence of a prerequisite. A conflict with a negative is held for review. S2 classification and P4 evidence verification still control publication.
- Citation catalogs carry the original field, UTF-8 start and end offsets, and quote. Model citations resolve against the exact selected source and stored spans. The adapter and native writer report role mismatch, source mismatch, invalid span, and missing evidence separately. Strict-schema, JSON, truncation, refusal and transport diagnostics retain their existing distinct codes. Attempt accounting retains the code and usage without the rejected payload, provider error body, prompts, or credentials.
- The policy is `cg2.evidence.3` and the classifier prompt is `cg2.semantic-prompt.3`. Older modeled Verified edges are projected as Review Required until revalidated. Historical records and human decisions remain readable. The consumed reliability entry point rejects the new policy before opening credentials.

The deterministic fixtures cover two legitimate refinements including a Bulgarian empirical-report refinement, two legitimate supports, two ambiguous overlaps, reversed input order, explicit Bulgarian and English negated prerequisites, sufficient-only alternatives, unrelated endpoints, and exact multibyte citation offsets. They implement expected admission behavior using scripted assessments.

## Next live qualification

Use the saved synthetic snapshot and prior for 17, the saved corrected projection for 26, and the original proposal for 41. Use the six independent contrast fixtures in `graph_semantic_contract_tests.rs` as native proposals with authoritative fixture spans. The fixtures are additional admission probes and do not change the existing development or held-out corpus.

| Scope | Maximum paid calls | Acceptance |
|---|---:|---|
| 17 | 1 S2 and 1 P4 | S2 identifies the necessary dependency in the correct direction and P4 admits it with grounded evidence. A disputed negative remains unresolved and fails this qualification target. |
| 26 | 1 P4 | `derived_from B → A` is independently Verified, with the source assertion and context plus target premise. |
| 41 | 1 P4 | The old extension proposal cannot become Verified. Record the independently selected relation and both claim roles. |
| Six contrasts | 6 P4 | Both extensions and both supports are admissible. Both ambiguous pairs remain Suggested or Deferred. |

The previous run averaged $0.003188 per metered P4 request and $0.004987 per S2 request. Nine P4 requests and one S2 request at those averages give a planning estimate of about **$0.034**. The strict schema and citation catalog can increase input or output usage.

Propose a **$0.80 aggregate configured-rate ceiling**. Under the already validated count-first mechanism and unchanged rates, nine P4 calls at $0.081920 and one S2 call at $0.036864 total **$0.774144 maximum reserved cost**. Cap every counted complete input at 24,576 tokens and each generation at 4,096 output tokens. Require new authorization and a new one-shot run gate. Use the same pinned models, one active priced request, a synced spend journal, no retries, and no separate compatibility request. Reuse a successful first evaluated response for scoped writer qualification. Stop before dispatch on a missing count or insufficient budget. Retain unknown reservations and preserve all outcomes separately from committed relation heads.

## Reproduce offline

The final native regression selection passed 340 tests. Both saved-artifact replay tests passed separately.

```sh
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib -- \
  providers:: graph_v2:: storage::graph_v2_ graph_v2_classification_runtime:: graph::

ARTHUR_CG2_FINAL_REPLAY_EVENTS=/absolute/path/to/reliability/run/events.jsonl \
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib \
  providers::graph_smoke::semantic_contract_tests::replay_saved_semantic_reliability_decisions -- \
  --ignored --exact

ARTHUR_CG2_REPLAY_EVENTS=/absolute/path/to/development/run/events.jsonl \
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib \
  providers::graph_smoke::quality::quality_replay_saved_benchmark_failures -- \
  --ignored --exact
```
