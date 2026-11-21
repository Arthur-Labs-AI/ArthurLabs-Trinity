# Drex Phase 2A development diagnostic

Phase 2A measures uncorrected Drex Max v1.1 predictions for the CGv2 ontology on Bulgarian and English text. The corpus and native collector are prepared offline. The editorial references still need a second independent review and adjudication. No Drex provider calls were made for this phase.

## Baseline and regression results

The clean audit checkout was `81b5e5be4dc2d16071ee1856c4ea964ff7c4d8ab` on `codex/cg2-independent-audit`. The audit repair is its parent `79c127c`. Phase 2A uses the same isolated worktree on `codex/cg2-phase-2a`. The main worktree remained at `56a2e6c415664b5c674df295a90bf58ce484f8f9` with its pre-existing changes.

| Check | Result |
|---|---|
| Full baseline Rust `cargo test --all-targets --offline --locked` | 1,437 passed, 5 failed, 47 ignored. Four pairing QR tests fail with `PlatformUnverified` on this host. The registry test reads schema version 17 where its enrollment assertion still expects 12. These failures occurred on the clean audit baseline. |
| Native bins and examples, run separately because the full command stops after the failed lib suite | 16 example tests passed. The binary test target had zero tests. |
| Root `npm test` on the baseline | 1,666 passed, 39 failed, 18 skipped. Failures include the architecture checks below, Linux-specific path and voice assumptions, and CLI/tool tests. With a temporary `python` alias, the broader rerun improved to 1,667 passed, 38 failed and 18 skipped. It did not resolve the runtime/path prerequisites. |
| Native architecture JS checks | 42 passed and 3 failed after the Phase 2A change. The failed checks already identify baseline code in `graph_qualification.rs`, `graph_quality.rs` and `graph_standing_spend.rs` for SQLite placement, logging and schema ownership. Treat these as existing architecture debt. |
| Arthur application tests and build | Initial run passed 647 of 648, with one Ideas screen timeout. Rerun with four workers passed all 648 tests, type-check and production build. |
| Final focused native graph regressions | 133 passed, zero failed, 18 ignored, including the separately tested plan entry point. |
| Python offline tools | Two diagnostic and four P6-B interface fixture tests passed. No private benchmark data was used. |

The audit's 17 ignored graph tests fell into four groups.

- **Eight externally gated operations:** P3 live evaluation, P6-A smoke, quality, reliability, final qualification, single-case continuation, standing qualification, and the P6-B entry point. They leave real provider behavior, billing, independent semantic quality and private qualification unverified. Those gaps matter for release and accuracy claims. Loopback tests cover embedding identity and dimensions, direct Drex-to-P4, verifier evidence checks, cost enforcement and revision fencing.
- **Six historical replays:** adjudication, quality, final qualification v3, the reliability regression, standing v6 and the SCR replay. They require archived runs and verify historical behavior.
- **Two archive-dependent dry runs:** preparation of the nine qualification inputs and validation of the exact standing qualification inputs.
- **One ledger initialization:** creates the spend authority once. It must stay excluded from regression runs on an existing ledger.

The other baseline Rust ignores are outside that filtered audit count. Phase 2A adds one ignored entry point with an offline plan mode and an explicitly gated live mode.

## Corpus and label provenance

The [editorial reference TSV](drex-phase2a.tsv) expands the original 56 scenarios into all 60 original focal and secondary pairs. It retains the original source sentences and independently checked the draft classifications against the ontology before collecting any predictions. All four secondary cross-pairs were checked individually. The focal labels agreed on this pass, with interpretation notes attached to borderline cases, including the implicit actor in `seed-05`. There was one editorial reviewer for this pass. No inter-rater agreement or independent human adjudication is claimed.

The set adds 56 original monolingual examples, balanced across BG and EN. Each supported language has five examples for each positive kind. BG has 13 `no_relation` cases and EN has 15. Each directional kind exercises both orientations in each language. Cases target necessary conditions vs sufficient triggers, causal lineage vs evidence, refinement vs evidence, exact contradictions vs disjoint scope, and replacement vs chronology. Source quotes, selected claim slots, rationales, provenance and editorial notes remain in the TSV.

| Group | Cases | Role |
|---|---:|---|
| Bulgarian | 48 | Primary |
| English | 50 | Primary |
| Mixed-source pairs | 18 | Optional robustness, reported separately |

Generate source-only review packets using two different seeds. The packet includes the selected exact quotes and full source objects. It omits the draft answers and challenge tags.

```sh
python3 -B tools/drex_phase2a.py --review-seed 17
python3 -B tools/drex_phase2a.py --review-seed 31
```

An independent bilingual reviewer should record kind, direction and rationale before seeing the editorial keys. Log disagreements, their resolutions and any unresolved cases before a paid run. Regenerate the frozen plan if a reference, quote, candidate or provider payload changes.

## Request design and authorization

One candidate goes to each call through the existing Drex Max v1.1 adapter with the native ontology criteria, exact selected source spans and both source texts. The diagnostic fixes the claim slots and uses literal source projections with generic grammatical fields. That controls extraction and retrieval variability. The result will characterize this classifier input format. A later test on normal P1 projections is needed for claims about the composed application. There is no Luna inference, embedding, S2, P4 or production calibration in this diagnostic.

| Scope | Maximum calls | Maximum local reservation |
|---|---:|---:|
| Primary BG and EN | 98 | $0.770770 |
| Primary plus optional mixed cases | 116 | $0.912340 |

The reservation is $0.007865 per call, rounded up from the provider's 262,144-token whole-request limit and published $0.03 per million input tokens. Output tokens are unbilled. This is a ceiling calculated from the provider contract. The ledger records reported usage and the estimated charge at the pinned rate. It cannot establish the invoice amount. [Drex model limits and pricing](https://console.nace.ai/docs/drex/reference/models)

The standing SQLite ledger passed its integrity check. It contains 43 settled calls, $0.271532 settled against the $5.000000 cumulative allowance, and zero outstanding reservations. Its remaining capacity is $4.728468 under the $1.000000 per-run limit. The collector uses the existing one-outstanding reservation, executes sequentially, applies zero retries, stops on failure and retains unknown-usage reservations. Only the exact request and a Drex credential are used with the declared SystemOne endpoint. Corpus labels, rationales and review records stay local.

Generate the offline approval plan in a new file. The digest binds the corpus bytes, model, endpoint, operation binding, per-request payload hashes and maximum budget. The following command only writes the local plan.

```sh
ARTHUR_DREX_PHASE2A_MODE=plan \
ARTHUR_DREX_PHASE2A_PLAN=/absolute/path/to/new-plan.json \
cargo test --offline --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib drex_phase2a_entrypoint -- --ignored
```

The prepared primary approval digest is `659f840a6aace6167d3fe997cac15d45bc390b2ead066a00e3e30aa6eadbd913`, for corpus SHA-256 `771ac2dfb9e0586a4ce414d08a49f27bdc1a8274d56a25bf8d8ab6f3bcd512fa`. These bind the current editorial candidate and must be regenerated after any adjudicated changes. The live mode requires the owner to approve that specific digest, exposure and cost after label review. The optional corpus has its own plan and approval. Scoring reads the frozen corpus and durable journals offline via `python3 -B tools/drex_phase2a.py --predictions /absolute/path/to/predictions.jsonl`. The report gives separate BG and EN scores, a primary aggregate and optional robustness results. It reports both scored and planned denominators, the kind confusion matrix, per-kind precision and recall, direction errors, false `no_relation`, confidence bins, Brier score against joint correctness, overconfident errors, margins, full probability distributions and token usage. Missing replies and abstentions remain visible.

## Calibration after measurement

Production receipt validation now recognizes Bulgarian and English only. Optional mixed-language robustness data cannot qualify a threshold. The existing 80 negative and 118 positive eligible-decision floors stay in the production fitter, per official language. Phase 2A uses neither floor and cannot issue a receipt. The policy keeps the same risk holds, S2 fallback, negative audit, independent P4 evidence requirement and lifecycle checks.

After raw measurement, identify which error classes remain at high confidence and whether margins add separation. Estimate exploratory coverage at candidate cutoffs while replaying existing routing holds. Treat those estimates as descriptive. Freeze any proposed selective rule on independent fit data, then validate it on disjoint BG and EN data with representative near-miss positives and negatives. Collect additional data only for plausible bypass classes and boundary cases identified by the diagnostic. A positive bypass would still use P4, and a negative bypass would remain subject to sampling. Current expected bypass coverage and dominant model error modes are unmeasured. There is no newly qualified Drex receipt.
