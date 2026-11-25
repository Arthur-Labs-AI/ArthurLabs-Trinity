# P6-A real-model quality benchmark preparation

[Post-benchmark remediation](post-benchmark-reliability.md) describes the new evidence policy and the pending live qualification. The original run and its commands below are historical. The old verifier receipt is no longer admissible.

[Final semantic remediation](final-semantic-remediation.md) records the v3 admission rules and the follow-up qualification plan.

## Smoke audit

The original run was read from its isolated SQLite database and append-only diagnostics. [Sanitized audit](smoke-audit.json) can be reproduced without keys, requests or source text in the export.

```sh
python3 scripts/cg2/audit_smoke.py /tmp/arthur-p6a-approved.VWcpuajm/run
```

The locked project descriptor was OpenAI `text-embedding-3-small` at 1,536 dimensions. All six vectors matched its space digest and input template. The P2 transport requires the returned API model ID to match the locked ID exactly. The embedding descriptor has no hidden server revision pin. Norms, finiteness, authoritative revision content, the project epoch, membership generations, claim publication hashes, source offsets, SQLite integrity and foreign keys passed. The embedding, Drex S1, OpenAI S2 and independent verifier grants were separate. The extraction grant was a one-shot fixture assertion tied to the project and exact synthetic source. It was never a durable application-wide permission.

**Partial coverage came from the P2-to-P3 handoff.** P2 emits whole-object and claim candidates on separate channels. P3 counts every endpoint without a claim ID as object-only before skipping it for classification. In this small project, A–B and A–C each had fully covered one-by-one claim combinations plus an object candidate. There were no missing vectors, truncated retrieval, partial claims or missing intended claim pairs. The two object hits were retained as diagnostics. They do not show that two claim classifications were deferred. The benchmark logs these lanes separately and computes recall against the current claim-pair references.

**The probe and P4 assessment were redundant model work for the same relation.** They served separate functions in the smoke runner. The probe opened the verifier route for that process, while the P4 call was the evidence-admission attempt that could publish. The probe used 3,658 input and 224 output tokens with an estimated cost of $0.009108. P4 used 3,664 and 230 at $0.009168. Omitting the repeated probe would have reduced the smoke's $0.034345 estimate to $0.025237. The quality runner reuses the narrow operation receipt only for the same pinned verifier, strict schema, instructions, bounded transport and P4 policy. Every proposed positive still receives its own P4 assessment. A different model, prompt, response schema, transport or policy invalidates the receipt. This is wire-operation compatibility from the smoke, with broader semantic qualification still open.

**The real negative-audit route has no coverage yet.** Drex proposed a contradiction for both pairs. S2 correctly overturned A–C to `no_relation`, which exercised disagreement handling for an S1 false positive. No S1 answer was a confident negative, neither route had an audit sample, and the smoke configured no fitted calibration. The offline test now demonstrates a sampled S1 false negative recovered solely by audit and accepted by P4. That is a scripted path check. D will record whether that path occurs naturally on real responses.

## Draft corpus and independent review

[Development corpus](development.tsv) contains 56 synthetic scenarios and 60 claim pairs. There are six positives for each of the seven kinds and 18 negatives. Four scenarios have a second independently addressable claim. Scenario language counts are 19 English, 19 Bulgarian and 18 mixed. Directions are measured from A to B. The first line of each object is the focal claim, and secondary lines marked with `¶` make additional counterfactual pairs. The file contains draft labels and rationales. **Independent review status is pending for every case.** The existing held-out evaluation file is excluded from the harness.

Use two reviewers who can interpret Bulgarian and English. Give each a separately shuffled packet with raw objects and empty annotation fields. Keep the TSV draft answer key and model predictions away from reviewers.

```sh
python3 scripts/cg2/review_packet.py docs/architecture/cognitive-graph-v2/quality/development.tsv --order-seed 17 > /tmp/cg2-review-one.json
python3 scripts/cg2/review_packet.py docs/architecture/cognitive-graph-v2/quality/development.tsv --order-seed 31 > /tmp/cg2-review-two.json
```

1. Reviewers independently choose atomic claim boundaries, exact source evidence and qualifier quotes. For each claim record polarity, modality, speaker, conditions, scope and time. Allow additional claims and record spans as UTF-8 byte offsets or unambiguous verbatim quotes. For each cross-object claim pair choose one kind and direction or `no_relation`. Record a short rationale, strongest counterargument and any plausible alternative. For `supports` versus `derived_from`, distinguish empirical support from the source's explicit inference lineage. For `supersedes`, identify replacement language and the rule replaced.
2. Before adjudication report the independent agreement matrix for kind, direction agreement among matched directional kinds, and agreement on modality and the required qualifiers. Report disagreements and their denominators. Use a third reviewer to resolve material conflicts. Preserve both raw forms and adjudication decisions. Remove unresolved cases or retain them in a separately reported ambiguity stratum without counting them as hard gold. Repair any draft wording, claim slots, or labels in the corpus. A change to the file invalidates an earlier review hash.
3. Freeze the exact bytes with SHA-256, distinct reviewer IDs, an adjudication note or record identifier, the set of all reviewed case IDs and a `checks` map. Each map value is `[A_claim_checks, B_claim_checks]`, one entry per reviewed line. Entries contain `polarity`, `modality` and `required_qualifiers` as exact source quotes. Compare the adjudicated pair labels/directions with the TSV. If a secondary cross-pair is positive, update the draft representation before approval. The admission file attests to real completed review. It is never generated from these synthetic labels. Retain signed-off forms alongside it. The gate validates the digest, structural coverage and distinct IDs. It cannot itself establish the reviewers' independence.
4. Fit Drex reliability bins using outcomes and review labels from a separate corpus of at least 16 independent, eligible labelled observations. Do not fit from the 60 comparison claims or the held-out split. Review the minimum size per bin and error uncertainty. Supply the disjoint source IDs and the SHA-256 of the reviewed observations with the calibration. A small minimum is a software gate rather than proof of reliable calibration. Do not invent bins or treat raw Drex probabilities as calibrated.

Review manifest shape, with illustrative empty fields only:

```json
{"dataset_sha256":"","reviewers":["",""],"adjudication":"","reviewed_cases":[],"checks":{}}
```

Calibration manifest shape:

```json
{"observations_sha256":"","source_ids":[],"calibration":{"descriptor":"","version":"","low_risk_min":0.0,"negative_min":0.0,"bins":[]}}
```

The descriptor is the deterministic P3 hash of the pinned Drex descriptor. The offline corpus test prints it so the final fit can bind the model and adapter. The current key is `52409437e5d854f552bdf368d4ef88f8d0abd1d229a4aaf812abb72002e02738`.

## Four comparable arms

P1 extraction and P2 indexing/discovery run once per scenario, on an isolated project. Each arm starts from a clone of the same checkpointed SQLite file and consumes the same ordered candidate list, anchors and ontology. Cap admission at three nominated claim pairs per scenario and report truncation. Report retrieval recall, Recall@3 and scheduled recall separately. Missing, ambiguous, split and unaligned extraction slots remain in the evaluation denominator. Extra accepted edges are counted. The exploratory run tracks source anchor coverage and retains projected claims for later review of meaning, modality, polarity and qualifiers.

| Arm | Semantic proposals | Independent verification |
|---|---|---|
| A | Drex only. Native anchors supply context to the verifier. Drex's original judgement and lack of citations remain intact. | All proposed positives go through P4. |
| B | GPT-5.4 mini on every scheduled candidate. | Same P4 verifier and policy. |
| C | Adaptive Drex → GPT-5.4 mini. Calibration, risk and evidence routing apply. Audit sampling is removed before dispatching S2. | Same P4 verifier and policy. |
| D | Same routing plus predeclared stratified negative sampling. The pilot samples all eligible negatives to exercise the route. | Same P4 verifier and policy, including recovered positives. |

Each arm keeps independent P3/P4 attempts and P4 relation heads. There is no sharing of semantic responses between arms, so monitor any variation in the independently collected S1 outputs. Same-candidate output pairs are preserved for paired analysis. No experiment tier weakens normal production routing.

Report exact-kind precision/recall/F1, strict label accuracy including direction, conditional direction accuracy with its denominator, candidate recall, confusion and false negatives, and independently grounded persisted precision/recall/F1. Separate verifier false accepts, false rejects and unresolved results. Compare audited predictions and exact recoveries, including those escalated **only** due to audit versus those already escalated for risk. Persist inclusion probabilities and seed. Audit-only recovery requires returned S1 `no_relation`, sampling eligibility, a D route caused only by audit, a correct S2 label, and a matching P4 Verified edge. Zero audit-only cases means insufficient route coverage. Do not claim a zero error rate. Report raw counts per kind and language and, after enough reviewed cases, use paired intervals clustered by scenario. This is development exploration. Keep calibration, tuning and any eventual frozen evaluation separate.

## Reservations and authorization

The observed smoke usage was $0.034345 estimated. Its singular verifier probe is setup evidence and excluded from expected per-relation cost. Smoke-like usage gives roughly $0.0009 for two extractions, $0.000016 for two embedding requests at the conservative smoke estimate, up to $0.000168 for three S1 batches, $0.043926 for three S2 batches, and $0.036672 for four P4 calls. Those illustrative assumptions sum to about $0.082 per scenario, or about $4.58 for 56. They are planning references only. Reasoning output, extraction size, how many positives reach verification and candidate count can change total cost materially. Run at pinned rates and record request/usage histograms. [Drex models and rates](https://console.nace.ai/docs/drex/reference/models) · [OpenAI S2 rates](https://developers.openai.com/api/docs/models/gpt-5.4-mini) · [Extraction rates](https://developers.openai.com/api/docs/models/gpt-4.1-mini) · [Verifier rates](https://developers.openai.com/api/docs/models/gpt-4.1) · [Embedding rates](https://developers.openai.com/api/docs/models/text-embedding-3-small)

The one-shot development runner uses a **$5 aggregate configured-rate ceiling**. A synced, private spend journal records each reservation before dispatch. One reservation can be active at a time. Reported usage releases the unused amount. Unknown usage or a provider overrun retains the reservation and stops the run. Existing native embedding, P3 and P4 limits remain in force. P3 and P4 permit zero retries. The runner refuses to reopen an existing execution directory.

The Chat Completions endpoint enforces the configured completion limit, including reasoning, and the pinned model's context window. It exposes no independent request-level input cap. The outer reservation therefore uses the documented model window as a hard input bound and preserves the existing prompt/response limits. It covers up to $2.127920 for one verifier call. The amount is released on metering, but the guard can stop before all $5 is settled if the next verifier reservation does not fit. Drex uses its documented whole packed-input cap and unbilled output. OpenAI embedding uses its per-input and batch limits. No probe is repeated. [Chat completion limit](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) · [Embedding limits](https://developers.openai.com/api/reference/resources/embeddings/methods/create)

The exploratory runner uses provisional synthetic labels and starts with the fixed 12-scenario pilot order, then continues through the remaining cases in the same authorization. Draft slot alignment is measured against the quoted source. Polarity, modality, qualifier fidelity and semantic accuracy require independent review. With no calibration, C and D use the existing conservative policy. D keeps the negative-audit policy, which requires calibrated confidence for sampling and thus has zero eligible negatives. Report that limitation explicitly. Scores use completed four-arm scenarios, and spending includes any final incomplete scenario.

Only with explicit authorization for one $5 exploratory development run:

```sh
run_parent=$(mktemp -d)
ARTHUR_CG2_QUALITY_REVISION="$(git rev-parse HEAD)" \
ARTHUR_CG2_QUALITY_APPROVAL=cg2-quality-development-once-5-usd \
ARTHUR_CG2_QUALITY_RUN_DIR="$run_parent/run" \
ARTHUR_P6A_ENV_FILE="$HOME/Projects/A.R.T.H.U.R/.env" \
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib providers::graph_smoke::quality::p6a_quality_live -- --ignored --exact
python3 scripts/cg2/summarize_quality.py "$run_parent/run/events.jsonl"
```

The output directory contains synthetic evidence, separate arm stores, the paired results and two journals. Estimated spending uses reported tokens at configured rates. Provider invoices and production project-wide spending controls remain separate.

## Validation

| Offline suite | Passed | Failed | Ignored |
|---|---:|---:|---:|
| Native provider and Graph regressions | 332 | 0 | 10 |
| Final quality-focused tests, overlapping the native run | 3 | 0 | 1 |
| Standalone graph benchmark contracts | 16 | 0 | 0 |

The focused suite checks corpus composition, reservations, the scoped receipt and model-change invalidation, A's source-context boundary, and native four-arm traversal including a scripted audit-only recovery through P4. It first exposed an audit flag incorrectly retained by A. The final tests confirm that A and C clear audit sampling while D retains it. The sanitized audit reproduced byte-for-byte and the blind packet contained no draft labels. Existing held-out files were unchanged. These counts are from the offline preparation at b00797e. The live run records its outcome and audit coverage separately.

```sh
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml \
  --lib -- providers:: graph_v2:: graph_v2_classification_runtime:: storage::graph_v2_ graph:: --nocapture
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib graph_smoke::quality -- --nocapture
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --example cognitive_graph_bench
```
