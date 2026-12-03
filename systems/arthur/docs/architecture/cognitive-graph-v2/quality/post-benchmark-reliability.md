# P6-A post-benchmark reliability remediation

The original development run at `680c6a1` completed 56 scenarios, 60 draft pairs and 681 reconciled paid requests for $2.012394 estimated. It used provisional synthetic reference labels. Its diagnostics and isolated stores were opened read-only for this review. No provider calls were made during remediation.

Original journal digests

| Artifact | SHA-256 |
|---|---|
| events.jsonl | `521ecd2b82e1f8a293852a80b8c78eaa3cab4d898768ee4c15291b765e722b26` |
| spend.jsonl | `cc1c889c8c54a1087b78f2387956330749227d2b8eb68f93b8a715ad9cac1586` |

## P4 return failures

All 67 generic `malformed` outcomes from 133 paid verifier calls reconciled with metered usage, ended in the `finished` attempt state and mapped to Deferred / ProviderUnavailable. Their reported output was 145–242 tokens against a 4,096-token limit. There were also three actual verifier applicability rejections, distinct from the earlier malformed returns and from classifier no-relation decisions where P4 sent no request.

The original transport and adapter discarded invalid response bodies and flattened several different failure paths. The SQLite stores preserve the usage, attempt state and normalized assessment when available. None of the 67 deferred attempts retains a usable raw response, individual parse failure or finish status. A root-cause count by specific failure type cannot be reconstructed. All 67 are recorded as unknown individual root cause. The audit can establish the following.

| Failure category | Historical evidence | Remediation |
|---|---|---|
| Invalid JSON or invalid structured output | Indistinguishable inside the generic bucket | Separate JSON decoding and schema failures. Reject missing fields, extra fields and invalid enum values. |
| Missing or extra fields | Indistinguishable | Enforce required nullable keys and keep strict object schemas. Remove the need to generate the attempt ID. |
| Evidence anchor or role mismatch | Indistinguishable | Resolve bounded side and span indexes to exact stored spans. Check assertion, context, premise and replacement roles. Still require both propositions and all qualifiers for verification. |
| Token truncation | Recorded output is far below the configured cap on all 67. Finish reasons were discarded. | Map a length finish to Truncated with preserved usage. |
| Refusal or transport failure | The code recorded Refused, Timeout and UnknownAttempt separately from the generic bucket. Historical entries do not establish whether an absent content payload or unexpected finish had another provider cause. | Keep refusal, timeout, unknown outcome and malformed provider envelopes distinct. A content-filter finish maps to Refused. |
| Unsupported semantic assessment | Indistinguishable from malformed format or citations under the old adapter | An independent alternative or negative can be a valid semantic rejection. An uncertain answer remains Suggested. An invalid direction/outcome combination remains an invalid response. |
| Incorrect error mapping | Confirmed for all 67 at the displayed outcome level | Store specific errors and keep protocol/citation failures Deferred. A semantic failure remains Rejected. |

P4 now receives original sources, selected claims and all relation rubrics without the proposal, confidence or earlier model judgements. It independently names kind, direction and applicability. The runtime compares that result to the proposal and will verify only an exact match with applicable source evidence. It also blocks factual contradiction involving nonasserted claims and rejects a reversed extension when the proposed source is a strict word-prefix of its target under matching modality, polarity and epistemic status. These are one-way vetoes. Neither rule proves a relationship. Version 2 of the evidence policy invalidates the old live receipt and presents older model-Verified edges as Review Required. Historical versions and explicit human decisions are preserved.

## Audit of all previously false or off-reference Verified edges

| Scenario and arms | Saved outcome and diagnosis |
|---|---|
| 07 A, 08 A/D, 09 A, 11 A, 12 A/C/D | Reversed `extends`. The fuller claim is A in 07, 09 and 11, and B in 08 and 12. The provider decisions and accepted P4 assessments already used the reversed A/B direction. Persistence preserved their direction. There is no evidence that object-ID sorting or canonicalization introduced the reversals. The native strict-prefix veto blocks 07 A, 08 A/D and 11 A. Mixed-language reversals in 09 and 12 require independent semantic determination. |
| 26 A | P1 selected the repeated filter finding on both sides. On B it dropped the decision to replace the filter at the inferred interval. P3 and P4 accepted `duplicates` for the narrowed pair. A verifier must consider the selected proposition together with the governing source decision. A proper `derived_from` edge also needs the actual decision projected by P1. |
| 41 C | The two claims are the five-test observation and the stopping-distance assertion for the tested configuration. S2 changed the draft-correct `supports` to `extends`, which P4 echoed. Spans were valid. The relation was semantically miscategorized. The independent prompt tests whether the observation justifies the target or actually extends the same proposition. |
| 51 C/D | Both providers received a claim projected as reported, but P3 and P4 treated the quoted rumour about the door as a factual assertion. The native applicability veto blocks the two saved acceptances. |
| 30 A/B | A split claim on B repeated the brake-slip finding rather than stating the decision based on that finding. The two `duplicates` persisted for that split pair are off-reference under draft slot granularity. This could be a genuine duplicate and is not established as a semantic error. |

Saved replay rejects all 12 draft-mismatched legacy positive envelopes from the former contract. Six still fail under the deterministic vetoes even when the previous incorrect direction or label is supplied as a matching independent answer. Scripted alternative assessments exercise the disagreement gate on all 12. They are counterfactual responses and do not establish that the revised live verifier will identify each alternative.

## System Two, retrieval and extraction

- B, C and D retained 9, 6 and 9 candidate-level malformed P3 results respectively. The affected request outputs ranged from 321 to 3,680 reported tokens, below the 4,096 cap. Raw rejected answers are unavailable. Corrected classification records decode failures at request level and anchor failures at candidate level. Strict contract tests cover wrong-direction and missing-field answers. Invalid responses and abstentions never revive a stale System One decision or bypass P4.
- The saved incorrect effective overrides were 18 and 41 in C and 16 and 17 in D. In 18 and 16, a previously correct dependency became a negative with no source citations. In 17 the sources were cited but the reason was insufficient basis. A negative that overturns a positive now requires an explicit no-predicate finding and grounded references to both assertions and their context. All three negatives become unresolved on saved replay. An adequately grounded S2 outcome retains priority. The false positive in 41 goes through independent P4 and remains a live qualification target. Uncalibrated routing stays conservative.
- In 05 and 38, source B extraction failed and P2 reported partial claims with zero claim candidates. The parser or wire failure detail is absent. In 30 and 35, each project had two scheduled split-claim candidates with no unique draft-slot match. No candidate cap, missing vector or spending limit caused these four misses.
- P1 now asks for the governing decision, inference basis and attribution in the extraction context. A qualifier quote may repeat elsewhere in the revision when it identifies exactly one span inside the selected authoritative anchors. Missing, ambiguous and unanchored quotes still fail. Extraction logs expose the typed failure and unmatched slot count. Retrieval reports scheduled candidates with and without a unique draft slot. The original corpus, slot definitions, partial-coverage flags and scores are preserved.

## Offline reproduction

Run the provider, domain and native graph tests with the paid tests left ignored. Replay only the saved JSONL via the exact offline test name.

```sh
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib -- \
  providers:: graph_v2:: storage::graph_v2_ graph_v2_classification_runtime:: graph::
ARTHUR_CG2_REPLAY_EVENTS=/absolute/path/to/original/run/events.jsonl \
cargo test --locked --manifest-path apps/arthur/src-tauri/Cargo.toml --lib \
  providers::graph_smoke::quality::quality_replay_saved_benchmark_failures -- \
  --ignored --exact --nocapture
```

## Proposed separate $1 live regression

Use scenarios 07, 26, 41 and 51 for the P4 path, 16–18 for disputed negatives, and source B from 05 and 38 for extraction. Clone the synthetic snapshots into a fresh disposable store. For P3 and P4 reuse the saved earlier-stage inputs and require the normal source and permission checks. For 26 also re-extract B first to test whether the inferred decision survives. Make at most seven S2 requests, seven P4 requests and three extraction requests, one at a time with no retries or duplicate probe. Count deferred and rejected decisions, citation and policy failures, and all request-level meters. Require zero false Verified on the targeted pairs and explicit recovery of the missing main claim in 26 before controlled UI qualification.

**Live execution remains blocked.** The current hard, provider-enforced context reservation for one pinned GPT-4.1 verifier call is $2.127920. The $1 gate must deny that call. At the existing prices and output limits, an independently enforced 24,576-token input ceiling for each request would give a worst-case schedule of $0.870812. A provider-enforced input or spending mechanism has to be verified before implementing that schedule. Keep the durable $1 aggregate admission, reconcile every request, retain unknown charges and stop on ambiguity. Obtain separate authorization only after the enforceable bound is demonstrated. No legacy receipt qualifies the changed operation.

**P6-B verdict: NO-GO for controlled UI integration.** The offline changes close specific acceptance and diagnostic paths. Live qualification of the new contract, including cross-language direction, support versus extension and the lost inference conclusion, is outstanding.
