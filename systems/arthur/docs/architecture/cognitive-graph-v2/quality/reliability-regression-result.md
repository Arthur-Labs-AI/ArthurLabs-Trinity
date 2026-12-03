# P6-A targeted live reliability regression

**P6-B decision is NO-GO.** The single authorized run reused the original synthetic projects and completed all nine targeted scenarios. It spent $0.044299 at configured rates, leaving $0.955701 of the $1 ceiling.

## Verified request admission

The test-only runner uses OpenAI Responses with the same pinned model revisions. It calls the free provider count operation on the same stateless input, messages, strict schema, reasoning settings and model snapshot used for generation. It rejects counts above 24,576 before dispatch. The generation request disables truncation, sets the server-enforced output limit, disables storage and selects standard pricing. It sends no tools or prior provider conversation. The existing journal admits one active priced request at a time, syncs the reservation before dispatch, reconciles metered use and retains reservations for unknown requests. The clients have automatic retries disabled.

At the input ceiling, the planned maximum of three extractions, six S2 calls and seven possible verifier calls reserves $0.833948. A native verifier veto can eliminate a paid call. The scoped compatibility response is the first evaluated verifier assessment and is consumed once against its exact native attempt. Thirteen generation calls were made, all reconciled. In every case the provider’s reported input count matched preflight exactly, output remained within its configured limit, and the peak combined spend and reservation was $0.064121. Direct checks of the journals and isolated SQLite stores passed.

| Stage | Calls | Input tokens | Output tokens | Estimated USD |
|---|---:|---:|---:|---:|
| OpenAI gpt-4.1-mini extraction | 3 | 1,879 | 545 | 0.001625 |
| OpenAI gpt-5.4-mini System Two | 6 | 21,194 | 3,117 | 0.029924 |
| OpenAI gpt-4.1 independent verification | 4 | 4,243 | 533 | 0.012750 |
| Total | 13 | 27,316 | 4,195 | 0.044299 |

Spending uses provider-reported tokens at configured rates. Drex classifications were replayed from the saved run, and no embeddings were generated. Provider invoices were outside the measurement.

## All recorded outcomes

| Scenario | Stage result and decision |
|---|---|
| 07 | The replayed `extends B → A` was Rejected as `predicate_failed`. Fresh S2 proposed `extends A → B`, which the independent verifier marked Verified. |
| 26 | Extraction recovered both the measured predicate and a distinct conclusion of a 200-hour replacement limit, with the measurement retained as context. S2 proposed `derived_from B → A`. Verification was Deferred as `invalid_citation`. |
| 41 | The blinded verifier independently selected and Verified `extends A → B`. This repeats the false acceptance against the draft `supports A → B` reference. A reports five trials, while B states the stopping-distance proposition in the tested configuration. |
| 51 | The saved proposal and fresh S2 both proposed `contradicts`. Both were Rejected by the native applicability gate because the relevant claim is reported. Neither proposal was dispatched to the paid verifier. |
| 16 | S2 proposed `depends_on B → A` and the independent verifier marked it Verified. |
| 17 | S2 returned a cited `no_relation` with `no_predicate_applies`. The resulting decision was Rejected as `no_relation`. It is a miss against the draft dependency. |
| 18 | S2 abstained. The result was Deferred as `pending_classification`. |
| 05 | Source B extraction succeeded with one complete, anchored uncertain possibility and its discussion context. Extraction only. |
| 38 | Source B extraction succeeded with one complete claim and the full sentence anchored, including the three-check context. Extraction only. |

The decision journal contains three Verified, four Rejected and two Deferred results. It includes both the saved and the fresh tests for 07 and 51. There was one malformed verifier assessment on 26, categorized as invalid citation. The raw rejected output was discarded, so the exact citation or role check that failed is unavailable. No malformed extraction or S2 results were recorded.

The accepted 41 edge is the blocking result for trusted UI integration. Case 17 also shows that the explicit citation and reason requirement can still admit an incorrect negative. Case 26 confirms extraction and proposal recovery while verifier citation reliability remains open.

## Artifact integrity

| Journal | SHA-256 |
|---|---|
| Reliability events.jsonl | `4f2c2eb699c1f07ae197670774768233c689815672d6907dd9f97c06fd32cfc3` |
| Reliability spend.jsonl | `de74cdefe697779697180e34620f66362ddbacf2a9c4abad6aef7b71e2c45388` |

The original benchmark journal digests still match the remediation audit. The original corpus and measurements were preserved. The native offline suite passed 336 tests. No production route was registered or enabled.

References for the budget proof are the [provider's counting guide](https://developers.openai.com/api/docs/guides/token-counting), [free counting policy](https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens), and [Responses request contract](https://developers.openai.com/api/reference/resources/responses/methods/create).
