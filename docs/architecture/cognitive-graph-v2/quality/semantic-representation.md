# P6-A Semantic Claim Representation

## Architecture audit

P1 owns claim identity and exact UTF-8 source spans in `cg2_claim_projections`. Each projection is bound to its project, object, revision, extractor version and source fingerprint. Membership generation and current revision are checked when reading and committing work. P3 selects one claim from each projection and validates its publication fingerprint. P5 owns invalidation, replay and graph evolution.

| Case | Retained evidence | Representation lost between stages |
|---|---|---|
| 17 | Full Bulgarian prohibition with the absent certificate and the separate certificate assertion | Extraction left the conditions array empty. P3 and P4 could treat the text as two unrelated facts without representing what would be forbidden if the prerequisite were absent. |
| 26 | Derived decision and measured finding in its separate context | P4 emitted an A/B direction separately from inferred-conclusion and premise roles. The labels, source direction and citations could contradict one another. |
| 41 | Empirical observation and the separate proposition about the outcome | A generic claim projection captures reporting and proposition predicates without indicating whether the two statements describe one event or whether one event supplies evidence about the other. P4 interpreted this distinction after selecting a kind. |

P3 stored a relation label and citations. P4 was blinded but returned a kind, direction, source side, roles and proof as partly redundant model fields. Evidence validation confirmed where the cited words occurred. It did not establish what those words meant. Policy `cg2.evidence.7` held unsupported disagreements and retained existing deterministic vetoes. The new representation needs to preserve that admission policy and use the same revision authority.

## Contract

SCR views are derived on demand from the selected current claim. Each view keeps the projected statement, subject, predicate, polarity, modality, epistemic status, conditions, quantification, temporal scope, exact assertions and context. The projection is distinguished from immutable source text. The interpretation references named assertion and context slots on that exact revision. It contains no model-generated predicate or replacement quotation.

Model readings attach a role to each selected source side and state the semantic relationship between those roles, including unresolved states. A positive reading requires an exact assertion on each side, any separately anchored context required by the existing grounding policy, and a resolved applicability finding. Native code maps accepted roles to ontology endpoints. A role, usable citation, prior hypothesis or lexical hint cannot alone establish verification. P3 and P4 produce separate interpretations. Blinded P4 receives original source material and the SCR contract without the P3 label or direction.

The source authority remains the existing projection and snapshot. Interpretations travel with the existing semantic observation and verification assessment. There is no independent SCR table, source ownership change, or rewrite of historical results.

## Admission and compatibility

- The resolved link and A/B role pair compile to the existing ontology label. The SCR wire has no independently chosen direction. The absent-condition and required-condition readings both compile to the same dependency semantics. A sufficient trigger cannot close the rest of the ontology as a negative.
- The OpenAI P3 adapter returns a reading with references to both source sides. Drex System One receives the same source view and role-oriented criteria. Its choice-only endpoint still produces an unqualified proposal and cannot supply or override P4 proof. The qualification reuses the saved S1 hypothesis on 17 and runs fresh S2 on 17, 26 and 41.
- P4 derives each citation role from its accepted link and endpoint roles. Rival evidence indexes resolve against the assertion slots on the named sides. The native writer still checks exactly grounded evidence on both sides, all existing context and qualifier requirements, modality, subject linkage, rival findings, applicability vetoes and current permissions. SCR disagreement or unresolved scoping holds the proposal.
- Policy `cg2.evidence.8` binds the new production-independent operation. Optional reading fields in existing JSON semantic observations and assessments preserve compatibility with saved artifacts. No SQL migration is required.

## Offline qualification and budget

Fresh English, Bulgarian and mixed-language fixtures cover all seven ontology kinds, a sufficient trigger, a reversed inferred conclusion, unresolved roles, a materially incompatible scope, invalid citation slots and an unresolved rival. The same P4 request is verified to be identical when the classifier proposal changes. Durable v6 cases replay under the original readings and under scripted SCR readings from the exact same sources. The older full-benchmark and one-shot raw journals were unavailable from temporary storage. The native scripted development benchmark and the two durable v6 replays were used for regression coverage.

The three saved source pairs were verified against the SHA-256-pinned v6 journal, the saved isolated SQLite projections and the existing synthetic corpus. Exact sources and extraction content were republished with new revision identities through the P1 writer. This preserves historical decisions in their original databases and allows 41 to be evaluated as a new support proposal in the qualification. The control fixtures use the existing strings and setup.

The six-case preflight admits at most six independent P4 calls and three S2 calls. The provider count measures the frozen complete input, including SCR schema and instructions. The existing runner enforces 24,576 input tokens and 4,096 maximum output tokens, with input truncation disabled. At the pinned model rates the worst-case sum is **$0.602112** under a **$0.65** per-run ceiling in the shared non-resetting $5 ledger. It permits one outstanding paid request and uses zero automatic retries.

## Live observations and second architecture revision

The single-response SCR run at `c21b952` used seven paid calls and cost **$0.047193** at configured rates. It verified the Bulgarian report refinement and held the English overlap. It persisted zero false Verified edges. Four expected positives remained unresolved. The mixed-language support control and 17 were Suggested. Cases 26 and 41 were Deferred.

The saved run isolated two different failures. P3 recovered 26's correct premise and conclusion roles but omitted the existing context slot, preventing writer admission. It correctly selected an observation-to-proposition link on 41 but separately assigned the target an incompatible role. The P4 response still bound the model's semantic reading to a relation-specific proof branch. On multiple inputs the model returned a branch inconsistent with its endpoint roles.

Policy `cg2.evidence.9` first elicits a neutral frame in a standalone blinded request. A frame selects a semantic link and the side bearing the link's named reference role. For inference that reference is the originating premise, which maps to the graph target. The counterpart role and edge direction follow from the frame. The second blinded request can assess applicability, reject rivals or leave the independent frame unresolved. It receives the verifier's own frame and the original sources. Both payloads exclude the classifier's proposal. P1 context is carried by the frame as an input obligation. Before a positive P4 result can qualify, the proof must explicitly report all reviewed context slots.

The revised plan allows up to six neutral P4 readings, six P4 proof reviews and three fresh S2 calls. Each P4 operation is capped at **12,288 input and 2,048 output tokens**. S2 stays capped at **24,576 input and 4,096 output tokens**. Each separate request uses exact provider counting before dispatch and reserves its configured-rate cost in the same ledger. The worst-case sum remains **$0.602112** under the **$0.65** run ceiling.

## Qualification result

**P6-B remains NO-GO for trusted model-generated relations.** The new representation recovers exact directional and contextual evidence on 26. The latest bounded live run produced no incorrect Verified edge and missed all five expected positives. The proof review and the interpretation of dependencies and empirical evidence remain unqualified.

| Revision | Paid requests | Provider input / output tokens | Configured-rate cost | Correct / false Verified | Missed positives | Suggested / Deferred |
|---|---:|---:|---:|---:|---:|---:|
| Single-response SCR · `c21b952` | 7 | 17,881 / 2,857 | $0.047193 | 1 / 0 | 4 | 3 / 2 |
| Split P4, first attempt · `9f53672` | 3 | 4,673 / 1,736 | $0.011318 | 0 / 0 | 5 | 0 / 6 |
| Split P4, bounded admission · `34f231b` | 13 | 17,320 / 3,890 | $0.050195 | 0 / 0 | 5 | 5 / 1 |

The first split run made three paid System Two calls. The ledger refused all six P4 generations before dispatch because its descriptor check still required a 4,096-token output cap. The fix accepts a positive lower output limit only on the counted path and reserves the exact enforced limit. Offline preflight now validates that counted descriptor before any case can execute. The following live run dispatched five neutral P4 readings, five proof reviews and three S2 calls. Its highest settled-plus-reserved amount was $0.065067. The runs produced no malformed paid replies or unsettled usage.

| Case | Expected relation or state | Latest P3 proposal | Independent reading | Persisted outcome |
|---|---|---|---|---|
| 17 | `depends_on` A→B | `no_relation` | P4 skipped because P3 kept dependency review open | Deferred for dependency review. No edge was written. |
| 26 | `derived_from` B→A | `derived_from` B→A with context | `derived_from` B→A with the exact premise and conclusion context | Suggested. Proof stayed unresolved. |
| 41 | `supports` A→B | `extends` B→A | `extends` B→A | Suggested. The incorrect proposal did not qualify. |
| Bulgarian report refinement | `extends` A→B | Frozen `extends` A→B | `extends` A→B | Suggested. Proof stayed unresolved. |
| Bulgarian–English support | `supports` A→B | Frozen `supports` A→B | `derived_from` B→A | Suggested for interpretation mismatch. |
| English overlap | Suggested or Deferred | Frozen `extends` A→B | `extends` A→B | Suggested. |

The architecture did not resolve semantic variation in the pinned models. The latest proof diagnostics preserved whether proof remained unresolved, but had combined applicability, context checks and the competing-interpretation flag into one field. The final offline instrumentation records those three causes separately alongside the cited rival findings. Earlier outcomes cannot be disaggregated retrospectively from the saved diagnostics. No further requests were made for the diagnostic-only change.

Configured-rate spend on SCR was **$0.108706** across 23 requests. The shared standing ledger totals **$0.271532** across 43 requests, with **$0 outstanding** and **$4.728468 remaining**. The totals use provider-reported usage at configured rates. Provider invoices were unavailable. The exact count, output cap, rates, reservations and reconciliation were independently checked against the durable journal. The 18 new case databases passed SQLite integrity checks.

The final offline suite passed 91 native tests, two exact-source v6 replays and the six-case admission dry run. The prior databases and corpora were preserved. A useful next experiment would independently adjudicate the underlying proposition and governed-action interpretations before choosing an inter-claim link, then measure which disagreements represent genuine ambiguity and which reflect model error. Another unchanged run cannot establish that distinction.
