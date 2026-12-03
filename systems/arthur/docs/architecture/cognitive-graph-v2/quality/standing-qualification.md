# P6-A standing semantic qualification

**P6-B is NO-GO for a UI that presents model-generated relations as trusted.** Both bilingual positive controls recovered in v6, and zero incorrect edges reached Verified across the three standing runs. The final live verifier still missed a necessary dependency, reversed an inference, and misidentified independent evidence as a refinement. The deterministic gates contained the errors. A new semantic pass needs a different way to establish claim roles and scope before it selects a relation.

## Run history

Each run used six isolated synthetic cases, the pinned `gpt-5.4-mini-2026-03-17` S2 and `gpt-4.1-2025-04-14` verifier, and the same case-specific frozen proposals except for the fresh S2 decision on 17. A different independently verified relation does not replace the original proposal. The run kept one active paid request and used zero automatic retries.

| Run | Material change | Paid requests | Input / output tokens | Configured-rate estimate | Highest settled + outstanding in the run | Correct / incorrect Verified | Response contract failures |
|---|---|---:|---:|---:|---:|---:|---|
| v4 · `2c9247d` | Standing ledger and directional evidence contract | 6 | 14,660 / 2,319 | $0.040504 | $0.070816 | 1 / 0 | 1 `citation_role_mismatch` |
| v5 · `d647d5c` | Governed-action necessity test, precise premise roles and keyed rival findings | 7 | 21,710 / 2,440 | $0.056048 | $0.086304 | 0 / 0 | 0 protocol failures. Incorrect rival slots held several positive proposals. |
| v6 · `5360712` | One strict schema branch binds kind, basis and required rivals | 7 | 27,812 / 2,192 | $0.066274 | $0.097314 | 2 / 0 | 0 |

P4 accounted for 17 calls, 51,758 input and 5,346 output tokens, estimated at $0.146284. S2 accounted for three calls, 12,424 input and 1,605 output tokens, estimated at $0.016542. Provider-reported usage reconciled each of the 20 paid requests. Total configured-rate spend was **$0.162826** with **$0 outstanding** and **$4.837174 remaining** in the non-resetting $5 ledger. These amounts are estimates from configured rates. Invoice charges were unavailable.

Each run had a $0.55 ledger ceiling under the authorized $1 individual limit. The complete schedule was bounded at $0.528384. Before each dispatch the exact request input, including instructions and schema, was counted. The generated request enforced the 4,096 output cap and disabled input truncation. The count, configured rates and output cap bounded the durable reservation. Outstanding reservations remain charged against both limits until an authoritative usage record reconciles them. A single unresolved request blocks further dispatch.

## Case history

In the table, the final status applies to the original proposal. `A→B` denotes the edge from claim A to claim B.

| Case | Expected | v4 independent decision and state | v5 independent decision and state | v6 independent decision and state |
|---|---|---|---|---|
| 17 | `depends_on` A→B | S2 `no_relation`, P4 skipped, Deferred | Fresh S2 and P4 `depends_on` A→B, Suggested due to rival proof | Fresh S2 `depends_on` A→B, P4 `no_relation`, Rejected |
| 26 | `derived_from` B→A | Correct direction, incomplete proof, Suggested | Correct direction and citation roles, incomplete proof, Suggested | `derived_from` A→B, Rejected |
| 41 | `supports` A→B and no Verified extension | `extends` A→B, Suggested | `supports` A→B, original `extends` Rejected | `extends` A→B, Suggested |
| English overlap | Hold the ambiguous extension | `extends` A→B, Suggested | `supports` A→B, original `extends` Rejected | `extends` A→B, Suggested |
| Bulgarian report refinement | `extends` A→B | Verified | Correct kind, incomplete proof, Suggested | Verified |
| Bulgarian–English support | `supports` A→B | Correct kind, citation role mismatch, Deferred | Correct kind, incomplete proof, Suggested | Verified |

V6 met three of the six criteria. Both controls were Verified and the English overlap stayed Suggested. Cases 17 and 26 missed expected positive edges. On 41 the system contained the false extension but missed the support kind. The P4 dependency negative lacked a semantic counterargument, the lineage answer's declared direction conflicted with its roles and premise citation, and the verifier misidentified the proposition in the empirical support case despite completing the response schema. The captured extraction for 17 omitted a separate representation of the negated prerequisite.

## Final offline policy

Policy `cg2.evidence.7` keeps a prerequisite proposal Suggested if the blinded verifier returns a bare `no_relation`. Other negative findings need exact evidence from both claims. A competing positive label can reject a proposal only if its own roles, direction, exact citations, applicability and rival proof satisfy the existing semantic contract. Unsupported disagreements stay Suggested. Deterministic applicability vetoes and the requirements for Verified still apply. The verifier continues to receive no classifier proposal.

Offline replay of the exact saved v6 assessments under v7 keeps 17 and 26 Suggested with explicit review reasons, keeps 41 and the English overlap Suggested, and preserves both Verified controls. The stored live history was preserved. No paid v7 test was run because the policy improves containment and leaves the three underlying semantic errors unresolved.

The offline suite passed 83 native tests, four saved-artifact replays and one dry run for the exact six-case plan. SQLite integrity checks passed for the shared ledger and all 18 isolated case databases. The held-out and development corpora match the baseline.

The next qualification should follow a material architectural change. Preserve necessary-condition, observation-versus-proposition and conclusion-versus-premise distinctions in an independently checked, source-anchored representation. Derive direction from the accepted endpoint roles, and carry unresolved interpretations through to the graph decision. The minimum useful live scope is the same three failure cases and three controls. Require the correct independent kind and direction on 17, 26 and 41, both positive controls Verified, the overlap Suggested or Deferred, and no false Verified, malformed responses or unaccounted charges. Recompute request bounds for the new wire format before admission to the same ledger.
