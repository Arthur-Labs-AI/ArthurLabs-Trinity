# CGv2 — semantic verification correctness remediation

23–24 November 2026, Europe/Sofia. Implementation `0ecf90e`; GUI layout correction `199680b`. No push, merge or release.

The five demonstrated false Grounded acceptances are blocked by the versioned native policy. All 13 Grounded records were independently reviewed against their complete original text: **six defensible, two disputed, five incorrect**. This is a provisional assistant source review, not owner adjudication or a human-validated gold benchmark.

The full 76-positive saved evaluation was replayed without providers. Of 71 saved assessments, the old native policy admits 13 as Grounded; the new policy admits seven and holds six for review. The six holds include the five false acceptances and one defensible supersession whose old response lacks the newly required endpoint witness. A separately labeled, source-backed offline regression supplies that witness and preserves the valid November-to-August supersession. No source-backed test witness was presented as a new Muse answer or persisted into the live graph.

**Readiness: suitable for supervised source review and a diagnostic demonstration; not signed off for dependable autonomous diagnostic recommendations.** Two source cases need owner adjudication, the new P4 generation contract has not had fresh authorized real-provider validation, and the conservative action-alignment gate has recall limitations described below. Same-model Muse evidence remains diagnostic Suggested, not Trusted/Verified.

## All 13 Grounded cases

The complete original bodies, selected claims, subjects, predicates, modality, citation anchors, revision bindings and review rationale are in [GROUNDED-AUDIT.md](GROUNDED-AUDIT.md) and [grounded-source-audit.json](grounded-source-audit.json). The table below concerns offline **new-policy admission**, not an in-place rewrite of historical records.

| Case | Kind | Source assessment | Old-policy reason | New-policy reason |
|---|---|---|---|---|
| G01 | supports | disputed | grounded | grounded |
| G02 | supports | disputed | grounded | grounded |
| G03 | supports | defensible | grounded | grounded |
| G04 | supports | defensible | grounded | grounded |
| G05 | supports | defensible | grounded | grounded |
| G06 | supports | defensible | grounded | grounded |
| G07 | contradicts | incorrect | grounded | ambiguous_primary |
| G08 | contradicts | incorrect | grounded | ambiguous_primary |
| G09 | contradicts | incorrect | grounded | ambiguous_primary |
| G10 | supersedes | incorrect | grounded | ambiguous_primary |
| G11 | duplicates | defensible | grounded | grounded |
| G12 | supersedes | defensible | grounded | ambiguous_primary |
| G13 | supersedes | incorrect | grounded | ambiguous_primary |

G03–G06 and G11 remain natively supported using their saved evidence. Support is evidence that increases justification, not entailment of every conjunct: the restart test does not establish reservation preservation, and the local-model pilot does not prove universal sufficiency. G12 is defensible, but its old proof does not satisfy the new endpoint contract; it stays a review case on that evidence. The focused source-backed native test accepts its actual new governing rule → actual old governing rule when the required witness is supplied.

G01 and G02 remain native Grounded in the saved-proof replay but are **disputed in the independent source review**. Do not count them as independently confirmed semantic successes. G01 needs experiment identity/causal-attribution confirmation. G02 needs a decision about whether evidence for clean-checkout testing sufficiently supports the particular command/revision/exit-status template. Exact questions and both complete source texts are supplied for owner adjudication.

## Confirmed false acceptances and root causes

- **G07 — queue capture versus open project:** the selected English claim asserts queuing a capture, while the Bulgarian claim prohibits opening a project before online verification. Both can hold. Its compound English anchor also mentions opening, allowing P4 to substitute a neighboring assertion for the selected claim. Exact citation validity did not establish predicate identity.
- **G08 and G09 — scope sentence versus opening prohibition:** “This baseline applies…” specifies scope; it does not assert an opening commitment. The old contract accepted a same-topic/source reading as incompatible propositions.
- **G10 — uniform-baseline effect as displaced rule:** the old endpoint reports an explanatory effect of the old route. It is not the governing route itself.
- **G13 — initiation-cost observation as displaced rule:** a historical consequence remains a fact even after its governing route is replaced. It cannot substitute for that route as a supersession endpoint.

The SCR adapter generated relation roles and semantic basis from the first reading's link enum, and filled conditions as Satisfied. Native checks verified enum coherence, citation positions, modalities and rival codes, but did not independently bind the selected predicate to the actual action or distinguish a governing rule from its effects. Broad anchors and full-source context therefore supplied an unselected proposition while all syntactic proof fields could appear valid.

## Implemented native and P4 fixes

New native policy: **`cg2.evidence.11`**, **`cg2.evidence.11.muse-diagnostic.1`**, **`cg2.evidence.11.luna-diagnostic.1`**. Historical 9/10 policies remain recognized and their records remain unchanged. New app P4 descriptors: Muse `cg2.verification.scr.muse-diagnostic.3`, Luna `cg2.verification.scr.luna-diagnostic.4`.

For contradictions and supersessions the second P4 review now supplies a typed selected-proposition witness: exact body predicate phrases, endpoint roles and separate action/scope/condition/time findings. Native acceptance additionally requires:

1. Each predicate quote matches exact revision-bound body text inside the independently selected assertion. Matching elsewhere in the body does not suffice. Repeated phrases outside that selected assertion do not make its citation ambiguous.
2. Predicate words belong to the selected projected predicate/subject/object/quantifiers; another clause from a large compound anchor cannot supply a different action. Sentence/clause-spanning predicate witnesses fail closed. Both predicate witnesses must also be covered by accepted non-context evidence citations.
3. Contradictions establish a SameReferent subject, aligned selected action phrases, compatible relevant scope/conditions/time, matching projected objects where both are explicit, and opposite commitments. Scope-only, explanatory and observation endpoint roles cannot qualify as incompatible propositions. A merely ExplicitlyLinked subject is insufficient.
4. Supersessions have governing propositions at both ends, including when the old rule is reported as historical fact. A historical fact needs an anchored normative operator or quantified commitment in the selected predicate's assertion clause. Quantifiers or operators borrowed from context or neighboring clauses do not qualify an explanatory effect as a rule.
5. Explicit displacement is quoted exactly from the independently read replacement side, and its direction is retained. Recency alone does not establish replacement.

For these strict relation kinds, normalized condition findings now come from the explicit review rather than being manufactured as Satisfied. Missing witnesses hold the proposal for review; they do not fabricate a negative decision. The rest of the semantic/citation/permission/source-currentness/rival/qualification gates remain active. No source IDs, corpus-specific predicate pairs, expected reference labels or exception lists enter production semantic logic.

Future extraction contracts are versioned to Muse `cg2.extraction.source-preserving.muse.5` and Luna `cg2.extraction.source-preserving.luna.4`. Instructions keep titles and scope/rationale context distinct from the selected predicate, require predicate words from the selected assertion, and preserve compound actions separately. Complete historical projections are explicitly reusable; no historical claim was rewritten or re-extracted, and no embedding was regenerated.

A narrow recovery correction also preserves the existing, separately gated legacy wire-budget upgrade: a completed old wire-budget failure can reach admission under the newer descriptor. It does not reopen pending/unknown attempts or repeat successful S1/S2 calls. The corresponding recovery/idempotency tests pass.

## Four Deferred P4 investigations

- Candidate `3c2d8245476ba11b9c1bc2237b85f278849705297fadac344ff908126d10e803`: the saved safe diagnostic proves B assertion index 1 was selected although only index 0 exists. The parser correctly rejected it.
- Candidates `a9da115929ebc2b644b92fd338a43bb00441fe01bbea272df6acc331c3b5cbd2` and `d7e3945812d457c4a827cabea9b76dbb5d7deef6d9e35c63def203ce8e20d235`: primary indexes 0/0 were valid, but old logs omitted additional-assertion/context selector arrays. The exact offending selector cannot be recovered from those logs. No raw response or explanation was invented.
- Reading request `d0a709cd3390a4495815f04dc3c0a8846254a41189a141389b20a78953dd0e68-reading`: the provider returned `incomplete` at the **2,048-output-token** limit. This is output exhaustion, not proof of a citation-parser defect. Its Deferred state is preserved.

The proven schema/observability gaps are fixed: P4 schemas constrain assertion indexes to the actual selected pair's ranges, bound and deduplicate additional-assertion arrays, and retain authoritative native checking even if a provider ignores schema. Safe validation diagnostics cover primary/additional/context indexes, reviewed context and rival evidence indexes, both direct and normalized envelopes. They record numeric values, cardinalities, invalid positions/shape, lengths and response hashes, with bounded arrays and no arbitrary response prose, credentials or headers.

Exact UTF-8 citation checks, finite dispatch limits and retry limits were not relaxed. The 2,048-token reading/proof output bound was not increased and no automatic truncation retry was added. The three citation failures and the truncated result remain historical Deferred outcomes; no new inference was authorized or performed to repair them.

## Entire saved evaluation and regression results

| Measure | Old native policy | New policy on the same saved responses |
|---|---:|---:|
| Positive records examined | 76 | 76 |
| Saved assessments available | 71 | 71 |
| Native Grounded admission | 13 | 7 |
| Ambiguous/review admission | 34 | 40 |
| Interpretation-disputed admission | 24 | 24 |
| Deferred without saved assessment | 5 | 5 |
| Newly introduced Grounded acceptance | — | 0 |
| Confirmed incorrect Grounded cases | 5 | 0 |
| Defensible cases retaining admission on old proof | 6 | 5 |

The one defensible hold is G12's missing endpoint proof, not a finding that its correct lineage is false. Its new-contract source-backed regression passes. The original 58 ambiguous/mismatched assessments are unchanged. The source review of 13 cases is provisional; a semantic precision percentage would overstate this evaluation.

Eight negative controls are retained in [negative-controls.json](negative-controls.json): R27/R28 were classified no relation; R30–R34 have historical positive classifications held ambiguous/disputed by P4; R29 is unselected. No control becomes Grounded under the new policy. An unselected control is not counted as a correct rejection. These results do not claim 8/8 correct classifications.

Independent held-out guard cases cover valid opposed encryption commitments, different selected actions/objects, different time applicability, merely linked subjects, a citation that names only the subject rather than the action, source-title leakage, a valid signed-manifest rule replacement, historical cost effects falsely labeled as governing rules, reversed displacement direction, missing displacement, and quantifiers borrowed from context/neighboring clauses. Real November-versus-August examples additionally test all five false cases and the valid route endpoints. These tests use explicit offline expectations; no fixture answer enters the application graph.

**Recall limitation:** the contradiction action gate is deliberately conservative. Literal action alignment can hold legitimate translations/synonyms, differently phrased actors, or incompatible positive functional-value assertions rather than automatically grounding them. This is not a general multilingual entailment solver. Retrieval, S1/S2 answers and their historical evidence are unchanged. Fresh real-provider behavior under the new P4 output contract is unmeasured; a further run would require clearly scoped authorization.

## Validation and application evidence

- Final focused CGv2 native suite: **177 passed, 0 failed, 19 ignored**. The two long unchanged 40-source tests were also exercised successfully in the earlier complete CGv2 run (**176 passed, 0 failed**, before the additional focused tests). No live-provider test was enabled.
- Frontend: **660 passed across 50 files**; the final Deferred-row layout-only correction additionally passed the Connections screen tests and the production frontend build.
- The full repository Rust suite is not claimed green. Eleven failures outside CGv2 reproduce on unchanged baseline `7bd56d9`, including stale schema-17 expectations against schema 18 and native security/platform fixtures; see [baseline-test-comparison.json](baseline-test-comparison.json). No unrelated production subsystem was changed to hide them.
- Rebuilt debug macOS application: **Arthur Studio Remediation**, isolated profile `dev.kaloyan.arthur.remediation-review-final`. The original ArthurLabs profile remains separate.

The real Connections inspector was checked for Native evidence supported, Ambiguous, Interpretation disputed, historical-policy review and Deferred states. Evidence policy and source revisions are visible. Deferred proposals have a separate inspection list and do not become map links. The GUI keeps **71 Suggested links plus five Deferred proposals**, with zero Trusted/Verified links. Historical strict-kind Grounded cases visibly require current proposition review instead of silently claiming fresh qualification. Historical rows and model responses were not rewritten.

Final verification at **00:22 Europe/Sofia, 24 November** confirmed byte-identical `arthur.db`, `graph-diagnostic-spend.sqlite` and project generation-audit files in **both** original and incremental profiles. The preserved incremental project has **40 ideas, 111 claims, 151 vectors, 1,289 observations, 71 Suggested and five Deferred records**. Its 13 historical Grounded reasons remain unchanged under their original policies; the offline 13→7 comparison was not written into those records. Provider accounting remains **896,465 microUSD reported / 201,957 microUSD historically unresolved / zero outstanding reservations**. Additional inference requests and cost for this remediation are **zero**. See [sqlite-provider-preservation.json](sqlite-provider-preservation.json).

Actual GUI evidence:

- [Historical Grounded case now explicitly requiring current proposition review](gui-historical-review.png).
- [Preserved native-supported pilot evidence](gui-native-supported.png).
- [Ambiguous](gui-ambiguous.png) and [interpretation-disputed](gui-disputed.png) inspector states.
- [Citation failure retained as Deferred](gui-deferred-citation.png) and [truncation retained as Deferred](gui-deferred-truncated.png), with the corrected list layout.
- [Empty Verified filter](gui-zero-verified.png) and [persistent Connections map after restart](gui-map-restarted.png).

GUI captures and final SQLite/accounting checks are included alongside this report. Screenshots are from the real rebuilt Tauri application, not mockups. A window activation/geometry issue was corrected with the previously authorized macOS Accessibility helper. No Connect All or paid verification action was invoked.

## Owner adjudication and readiness

The two decision questions are supplied with complete sources in G01/G02 of [GROUNDED-AUDIT.md](GROUNDED-AUDIT.md). G12 needs new-contract endpoint evidence for a fresh provider-backed qualification; the saved historical classification and its direction remain intact. The five demonstrably incorrect historical Grounded records remain auditable under their old policy and visibly require review; they were not deleted or relabeled in place.

**Diagnostic demonstration: yes, with supervised source inspection and the current policy/history distinction shown. Dependable autonomous diagnostic recommendations: not yet. Trusted/Verified qualification: unchanged and separate.** No additional inference, full-corpus live reprocessing, push, merge or release was performed.
