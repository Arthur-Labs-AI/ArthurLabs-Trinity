# Arthur Studio CGv2: semantic root-cause audit

23 November 2026 · project `6e434e5e-8c40-4d3b-90f3-7661ee12f677` · execution implementation `05d991c` · audit starting HEAD `08c588f`.

## Finding

The graph is sparse for two separate reasons: **candidate selection excludes several readily defensible bilingual relations, and most selected positives do not establish a uniquely supported semantic interpretation.** A historical failed extraction exacerbated coverage but does not explain the known restart omission by itself. There is no evidence of lost successful HTTP responses or missing SQLite publication of accepted proposals.

The strongest retrieval finding is more specific than “K is too small.” Semantic-only bilingual hits lose reciprocal-rank fusion to same-language hits with both lexical and semantic votes. The two semantic quota slots are shared across all focus claims, with duplicate rank-one nominations competing for them. Object candidates also consume the same budget as claim candidates, but are never expanded into classifiable pairs. High object similarity therefore does not rescue the corresponding claims.

P4's four grounded outputs are **diagnostic native acceptances**, not four independently established facts. Two have clear support in this review; two concern experiment/decision lineage and need primary-kind/causal-origin adjudication. Conversely, some non-grounded outputs are defensible relations held by subject-resolution mistakes, finer-grained interpretation disagreement, or the deterministic predicate-prefix gate. Increasing acceptance indiscriminately would also admit clear false positives.

No paid requests were dispatched. No live project, job, relationship, prompt, ontology, gate, or application source was changed. The changes consist of this audit, project-specific evidence exports, and an offline ranking harness. No push, merge or deployment occurred.

## Evidence and reading guide

This audit read all 40 original sources and all 111 current claims, independently compared them with source context, examined all 31 persisted positive records, all 796 normalized S1/S2/effective decisions, all project semantic requests, current and historical job records, retained verification attempts, the live Muse generation ledger, archived posthoc cases, and the actual retrieval/provider/native/UI code. Claims about prior execution were checked against those records rather than accepted from the previous report.

- [Source-by-source extraction review](extraction-review.md): complete original text, every selected claim, exact anchors, context and qualifier metadata, and individual quality notes for all 40 ideas.
- [Reference judgments](reference.json): 14 source-supported cases, 12 disputed cases, eight negative controls, and their actual pipeline disposition. All remain a single assistant's review, **not an owner-adjudicated gold benchmark**.
- [All 31 P4 case dossiers](p4-review.md): both original sources, both claims, both classifier decisions, retained reading/proof/evidence, native result and independent root-cause explanation.
- [S1/S2 disagreements](s1-s2-review.md): all 21 negative-to-positive promotions and all 12 S1-positive transitions, with source and case references.
- [All 780 idea-pair dispositions](idea-pairs.csv): observed candidate/proposal coverage and earliest observed stopping stage; `not_adjudicated` is not a negative semantic label.
- [Measurements](measurements.json), [selected decisions](selected-decisions.json), [execution records](execution-records.json), [positive records](positive-records.json), [corpus](corpus.json), [reconstructed retrieval cases](retrieval-cases.json), [replay summary](replay-summary.json), [provenance and hashes](provenance.json).

The original evidence archive was found at `/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-muse-live.zip`. Its sibling directory contains stage metrics, generation audit, source snapshots, posthoc cases, recovery response/helper provenance and GUI/restart records. The live SQLite database was opened with `mode=ro` and backed up to `/tmp/arthur-semantic-audit/snapshot.sqlite` using SQLite's backup API. Only this project's exports are included here. No credentials or unrelated-project data are included. Hashes identify the inspected files; they do not make mutable filesystem artifacts intrinsically immutable.

Source/claim numbers such as `27.2` mean idea 27, stored claim 2; IDs and revisions remain in the dossiers. Model outputs are retained normalized native records. The live generation ledger stores dispatch/model/usage/status, **not full raw responses**. A full raw-wire reproduction is consequently impossible for some cases, most notably invalid P4 citation P19. Do not treat normalized proof findings as a verbatim reasoning transcript.

## A. Pipeline accounting

| Stage | Input → output | Rejection, deferral, deduplication and limits |
|---|---|---|
| Sources | 40 current ideas → 40 matching immutable source revisions | 21 English, 19 Bulgarian; all source title/body pairs exactly match checked-in authentic TSV. No current revision mismatch. |
| P1 main run | 40 completed HTTP responses → 39 accepted extractions / 108 claims | One source, idea33, failed native exact-citation validation. The invalid main response did not publish claims. |
| P1 diagnostic/recovery | One separately metered genuine response → recovered idea33 / three claims | Manual publication of the genuine response, not automatic first-pass success. Failed history remains. Current total 40 complete / 111 claims. |
| P2 | 40 objects + 111 claims → 151 vectors | 40 embedding HTTP requests, confirmed by 80 indexing reports with 40 nonzero requests. Current vectors have 1536 coordinates and no failure. Claim/object spaces and input hashes are validated by storage code. |
| Discovery / plans | 40 per-source plans → 796 unique native claim-pair observations | Historical plan manifests: 39 partial-claims/one-missing-vector; recovered source plan complete. All 40 bounded. Eligible distinct-object claim pairs = 5,999; unique idea pairs = 780. Selected 796/5,999 claim pairs and 284/780 idea pairs. These are coverage, not semantic recall. |
| Pair reuse | 1,119 classifiable nomination instances → 796 new unique decisions | Current plans record 305 cached negatives and 18 shared-pair references: 796 + 305 + 18 = 1,119. References and cached negative counts are not additional HTTP work or additional unique claim pairs. Zero current plan shared-deferred/cached trusted/user-rejection counts. |
| Drex S1 | 333 finished HTTP requests → 796 decisions | 784 no_relation; 7 supports; 3 duplicates; 1 extends; 1 contradicts; 0 uncertain. No missing current S1 result. Native max batch three; 333 is not a count of pairs. |
| Muse S2 | 796 finished HTTP requests → 796 decisions | 764 no_relation; 31 positive; one abstain. Every candidate routed through S2 because confidence qualification is absent. |
| Native effective | 796 S2 outcomes → 763 resolved negatives + 31 positives + two unresolved | One S2 negative held by prerequisite review; one abstention. Not two unfinished HTTP calls. |
| P4 | 31 positives → 31 blind readings + 27 proof calls | 58 HTTP requests. Four readings do not reach a positive proof branch. Thirty assessments persist; one invalid-citation outcome has no retained accepted assessment. |
| Native storage | 31 attempted positive proposals → 30 Suggested + one Deferred | Reasons: four grounded, 17 ambiguous_primary, nine semantic_interpretation_mismatch, one invalid_citation. Zero Rejected, zero Trusted/Verified. Rejected candidates and semantic negatives are not all materialized as relationship rows. |
| Connections | 30 Suggested claim links → 13 distinct linked idea pairs | Eighteen ideas have Suggested edges; 22 do not. Deferred is not a Suggested map edge. Claims sharing an idea pair are retained separately, not deduplicated into 13 relationship facts. |

HTTP accounting: 41 P1 + 40 embeddings + 333 S1 + 796 S2 + 58 P4 = **1,268 inference requests**. The live ledger independently has 41 extraction dispatches, 796 S2 dispatches and 58 P4 dispatches, each with a returned event: 895 Muse calls. Drex and embedding counts come from their native ledgers/index reports, not Muse's JSONL.

Database integrity: `quick_check=ok`, zero foreign-key violations. All 267 stored P1 anchor/context/qualifier spans and all 105 persisted relation evidence spans match UTF-8 source slices exactly; Suggested-only evidence comprises 99 of those 105 spans. This establishes quotation integrity, not semantic entailment. Deferred evidence is the proposal's retained evidence, not the discarded invalid verifier response.

There are 81 historical job rows: **40 current partial and 41 stale**. Joining source/project generations yields exactly 40 current jobs. “All 40 terminal partial” must not be read as “only 40 historical job rows.” Current plans record 536 unresolved object-only nominations in aggregate; that is a per-plan object coverage count, not 536 lost unique relationships.

A missing Suggested relationship can stop at candidate selection, S2 no_relation/unresolved, P4 citation failure, or a semantic hold. The six source-supported unselected cases below stopped before S1. P4 holds still create Suggested edges except citation failure. Thus “not grounded” usually does **not** mean “missing from the diagnostic graph.”

## B. Independent relationship reference and corpus density

The frozen ontology is claim-level, distinct-object and directional. Topic association is insufficient. Internal experiment-to-decision relationships within one idea, such as idea37's interviews and prototype choice, are not eligible cross-object graph edges. Multiple clauses in one source must not be counted as independent inter-idea links.

The source-first shortlist is deliberately conservative. Source-supported means the original sources provide a defensible predicate; disputed means actor, scope, causal origin, modality or primary relation needs adjudication. Neither group is human ground truth. The source review preceded the detailed model-case audit, but the reviewer knew the mission and named omissions; this is not a blinded experimental benchmark.

| Ref | Source-supported relationship | Observed earliest loss / result |
|---|---|---|
| R01 | 1.1 ↔ 2.2 duplicates: one owner per active workflow | Retrieved; Drex duplicates; S2 extends; blind P4 duplicates; interpretation mismatch Suggested. |
| R02 | 16.3 ↔ 17.1 duplicates: settings choice does not authorize cloud exposure | No selected claim pair. |
| R03 | 15.1 → 14.1 supports: 31/32 offline single-file successes | No selected claim pair. |
| R04 | 15.2 → 14.2 supports: multi-file context losses substantiate context limitation | No selected claim pair. |
| R05 | 25.1 → 21.1 supports: moved-source refusal tests ownership-bound access | Retrieved; correct supports; P4 incorrectly reads dependency; Suggested mismatch. |
| R06 | 25.1 → 21.2 supports: cached permission does not survive move | Correct supports; grounded diagnostic Suggested. |
| R07 | 25.1 → 22.2 supports: moved file is not opened by old workflow | No selected claim pair. |
| R08 | 27.1 → 26.1 supports: author-tree-only passes justify clean checkout | Correct supports; grounded diagnostic Suggested. |
| R09 | 27.2 → 26.1 supports: clean-copy failures justify clean checkout | Same supports/direction; P4 rationale-vs-observation and unlinked subject; mismatch Suggested. |
| R10 | 27.3 → 26.1 supports: explicit failure-based rationale | Same supports/direction; P4 rationale-vs-observation; mismatch Suggested. |
| R11 | 28.1 → 27.1 derived_from: explicit experiment-to-template origin | S1 supports; S2 correct lineage; P4 invalid citation Deferred. |
| R12 | 27.1 → 28.2 extends: specific report refines same experiment | S2 correct refinement; P4 proof passes predicate but native lexical compatibility holds Suggested. |
| R13 | 34.2 → 33.3 supports: completed steps remained intact in restart test | No selected claim pair. |
| R14 | 19.1 → 18.1 supersedes: November explicitly replaces August route | No selected claim pair. |

These are 14 claim-level judgments across **nine** idea pairs. Six claim-level relationships across **five** idea pairs have no selected pair: R02, R03, R04, R07, R13, R14. Seven of the 14 have Suggested rows (six with the expected primary kind); one is Deferred; six have no proposal. Two have grounded diagnostic outcomes with the expected label. Four of the nine reference idea pairs appear in the Suggested graph.

Expected shortlist kind distribution: nine supports, two duplicates, one derived_from, one extends, one supersedes. No clearly required depends_on is established in this shortlist. The cold-start offline/online pair is a strong contradiction candidate, but prior authentication and what “cold start” requires should be settled by the owner. It is in the disputed set, not silently counted as confirmed contradiction. Twelve of 14 source-supported cases cross source languages; two are English/English. Language is the original-source language, not the sometimes-translated claim language.

Disputed cases include ledger actor specificity, offline cold start, handoff recovery, memory provenance vs exclusion, permission vs moved-file action, concrete consent obligations, partial restart evidence, and experiment causal lineage. The eight negative controls preserve distinct-subject examples and hard topical negatives, including graph links vs memory, search evidence vs build testing, and traces vs access authorization. All exact source text is available for owner review in the companion artifacts.

**Density conclusion:** the corpus contains useful deliberate relationship clusters, but it is not established as densely related under all seven predicates. Many sources describe separate policies; some contain only internal relationships; office meetings/plants and optional shortcuts do not need graph links. Nine supported idea pairs are a lower bound, not an estimate of all valid pairs. We cannot certify the remaining 771 pairs as unrelated. Thirty proposal rows concentrated in 13 pairs is neither an exhaustive result nor evidence by itself of low relation recall. The supplied 780-row inventory separates coverage from adjudication.

## C. P1 extraction: demonstrated defects and their limits

P1 is not uniformly losing meaning: 40 current sources validate and most operative qualifiers survive either in statements, anchors or full source bodies. Both S1 and S2 receive `SourceClaim { revision, projection, source_title, source_body }` (`semantic_representation.rs:13`), and P4 gets the same source-bearing objects. The claim projection is not the model's only context.

Nevertheless, exact citation validation does not establish faithful extraction:

1. **Conditional force is changed in metadata.** Idea10.1 maps “even when exact words differ” to `only_when`; idea5.2 maps temporal “after a slot was reserved” to exclusivity. Several offline test conditions are encoded only_when. These are not logically interchangeable. Idea26.1 labels “Before publishing…” only_when on the testing action; the intended rule is that testing is necessary before publication. Sources permit correct interpretation, but algorithms using metadata can misread necessity.
2. **A distinct selected assertion is omitted.** Idea20 selects reserve retention and release of unused reserve but no independent claim for keeping configured-tariff totals separately. That obligation survives inside a broad anchor, so it is readable as context; it cannot be selected as its own relationship endpoint. No second-source relationship about that specific obligation is demonstrated here.
3. **Meaning is rewritten.** Idea34.3 transforms “which supports the separate unknown-result state” into an uncertain hypothesis that such a state exists. That substitutes existence/uncertainty for a source-backed justificatory assertion. The original rationale has no faithful dedicated stored claim. This can impair the 34/33 relationship, although 34.2/33.3 remains expressible and is independently lost in retrieval.
4. **Antecedents are underrepresented.** Idea27.2's “both” lacks explicit context pointing to the first sentence; idea25's “the run” and “the owner” and idea18's “That” are similar. Full source remains, but selected evidence/proof subject linkage is fragile. P4 P21/P30/P31 show unlinked/uncertain readings consistent with this risk; the retained record does not prove P1 was their sole cause.
5. **Title and duplicate propositions consume slots.** Idea2.1 is weaker title-derived ownership; idea9.3 is a title question; idea11.4 is scope repeated as a standalone claim. Two of Drex's positives subsequently rejected by S2 use idea2.1. This is demonstrated input redundancy, not a claim that removing it would yield a known graph gain.
6. **Literal modality equality is brittle.** Near-equivalent source assertions can become assertion vs requirement, or possibility vs assertion, across languages. Native refinement compares those enums exactly. Claims 1.2/2.3 illustrate why extraction conventions affect downstream gates even when source meaning is recoverable.

No P1 change was made. The 40-entry extraction review records retained assertions, omissions, qualifiers, anaphora, negation, cross-language fidelity and possible redundancy individually. There is no demonstrated Bulgarian mistranslation accounting for all sparse output. No independently supported relationship is proven unrecoverable from **all** retained source context; the narrower confirmed issue is loss of faithful selectable propositions in ideas20 and34.

## D. P2 discovery: how valid candidates disappear

### Implementation traced

`storage/graph_v2_index.rs` constructs one object document (`title + newline + body`) and one document per claim, appending exact anchors/context/qualifier quotes absent from the statement. It loads revision/generation/space/template/input-hash-matching vectors; vectors are normalized at publication and energy-checked on decode. Dot product in retrieval is therefore cosine for accepted stored vectors. No mixed embedding identity, dimension mismatch or current missing vector was found.

`graph_v2/retrieval.rs` compares object with object and claim with claim; same-object pairs are excluded. It uses Unicode lowercase exact lexical terms, BM25 with separate object/claim document frequencies, cosine ranks, reciprocal-rank fusion `weight/(30+rank)`, and channel quotas. There is no translation, stemming or bilingual lexical expansion. Graph traversal reads the **legacy `relations` table**, which has zero edges for this project; it supplies no graph hits here. Separately, evolution's incident-edge handling expands claim products for already incident CGv2 proposals.

Defaults: initial20/min8/max120, exhaustive only at ≤10 objects, per-target-object8, two slots per enabled channel, depth160, two graph hops. Adaptive budgets for this corpus are 39/41/43, not120; the max is a ceiling, not the nominal budget. Rankers include object and claim pairs in the same selection pool. `classification_inputs` then skips object endpoints. `unresolved_object_only` records the uncovered object nominations, but does not expand them. No source-pair blacklist or language restriction explains the omissions.

For a bilingual pair, semantic rank1 contributes about .0323 if there is no shared lexical term. A modest same-language pair with two channels can exceed that score. Only two globally pooled semantic quota nominations are protected. Rank1 exists separately for every focus claim; quota ties prefer the already fused ranking index. With three or four source claims, a rank1 candidate can therefore miss the protected quota and lose the final selection.

This is a confirmed selection mechanism, not evidence that all same-language hits are false. Cost-bounded discovery is legitimate, but these tests show its current priorities sacrifice supported bilingual relations while still nominating the source objects.

### Offline native replay and historical limits

The harness in `tools/cg2_semantic_audit` compiles the **actual unchanged retrieval.rs** into a separate executable and uses stored vectors and reconstructed native document text. No provider code is linked. Default selections are checked against a second implementation of the selection loop over native full ranks. The synthetic larger-budget runs change selection only, never create model decisions.

Two snapshots are compared: current complete corpus; and historical reconstruction omitting idea33's three claims and its object vector from the other39 plans, with the recovered idea33 plan using the complete corpus. Legacy graph is empty. Original discarded ranks and time-specific full rankings were not retained. Reconstructed ranks below are **not claimed to be historical recorded ranks**.

The historical base replay selects 1,622 slots: 1,070 claim nominations and552 object nominations, 756 unique claim pairs. Actual current plans account for1,119 classifiable instances after reuse. Their49-instance excess over base selection occurs in eight source plans (ideas26 +8,28 +3,27 +13,32 +3,5 +5,7 +3,1 +2,25 +12), consistent with incident-edge expansion in evolution. Forty owned observations are absent from pure historical base ranking. Thus this replay is a controlled base-ranker reconstruction, **not an exact chronological replay of all 796 decisions**. It must not be reported as a replacement execution or as proof that40 observations were corrupt.

Current base replay: 1,622 slots,1,061 claim nominations,561 object nominations,744 unique claim pairs over282 idea pairs. Restoring vectors can change both BM25 corpus statistics and rank competition; it need not monotonically increase selected pair counts. Existing CGv2 incident expansion and execution order are intentionally excluded from this comparison.

### Named omissions and reconstructed ranks

| Pair | Reconstructed evidence | Earliest actual loss |
|---|---|---|
| Old default review path18 / New review route19 | 19.1→18.1 semantic rank3 but fused rank122; 18.1→19.1 semantic17/fused181 historical,185 current. Both focus budgets41. Object pair selected in both directions. | All nine claim combinations absent from796 observations. Selection, not failed semantics or absent embedding. |
| Restart33 / restart test34 | After recovery, 33.1→34.1 semantic2/fused98; 33.3→34.2 semantic10/fused140. Current reverse34.2→33.3 semantic10/fused80; budgets41. Object nomination selected. | No selected pair before or after recovery. Historical34 plan had no33 claims; current replay still omits them. |
| Local summaries14 / pilot15 | 14.1→15.1 semantic1/fused118; reverse15.2→14.2 semantic1/fused80 historical,81 current; budgets41. Object selected. | Both supported claims omitted before S1. High-quality semantic retrieval was available. |
| Cloud consent16 / boundary17 | 16.3→17.1 semantic5/fused112 historical,110 current; budget41. Semantic rank1 for16.1→17.2 also unselected. Object selected. | Selected-source relevance never becomes classifiable consent-equivalence pair. |
| Source boundaries21 / changing access22 | Object semantic3/4 selected; relevant claim pairs below pooled cutoff. | No automatic claim-product expansion for merely nominated object pair. Whether each pair has a relation remains separately adjudicated. |

The ranks use actual stored vector coordinates and native ranking code. Exact channel maps and selection membership for both directions appear in retrieval-cases.json.

### Recovery freshness

The39 existing manifests were not rebuilt: partial_claims=true and missing_vectors=1 remain persisted; only33's new manifest is complete. `save_graph_claims` publishes the projection through journaled storage. SQL triggers `cg2_evolution_claim_added/changed/removed` in `cg2_v17.sql:65–80` advance only that object's source generation, not all neighboring discovery frontiers; embedding publication has no corresponding global discovery refresh. Evolution plans are made only inside `if plan.is_none()`. Current complete data does not invalidate completed historical bounded plans automatically. Revision/membership/project clocks fence stale work, and new source processing can expose some pairs; this is different from refreshing a global candidate frontier after new projections/vectors appear.

Recovery therefore leaves a confirmed **incremental-completeness gap**. Rebuilding historical plans in place would be incorrect: they are the decisions' provenance and protect against duplicate dispatch. A future fix should append a separately identified discovery delta, preserve old decisions and require existing accounting/authorization rules. For the named restart relationship, freshness is a contributing historical issue, not sufficient explanation: current selection still misses it. No defensible count of additional valid relations attributable solely to stale39 plans can be established from retained ranks.

### Coverage and cost tradeoffs

| Original-source language | Eligible distinct-object claim pairs | Actual selected | S1 positive | S2 positive |
|---|---:|---:|---:|---:|
| English/English |1,654|400|2|12|
| Bulgarian/Bulgarian |1,277|334|0|3|
| Mixed |3,068|62|10|16|
| Total |5,999|796|12|31|

Mixed selection is62/3,068 (2.0%); same-language734/2,931 (25.0%). This is a major selection skew, not a language-accuracy estimate. Mixed pairs are51.1% of eligible claim pairs but7.8% of selected pairs. Some Bulgarian claims were translated into English during extraction, adding lexical votes for those particular sources; this helps explain why the bilingual ledger and build clusters survive while untranslated bilingual clusters do not.

| Current base-ranker scenario | Unique claim pairs | Idea pairs | Object slots | Supported shortlist selected |
|---|---:|---:|---:|---:|
| Default adaptive39/41/43 |744|282|561|4/14|
| Same slot budgets, claim-only admission |1,083|356|0|5/14|
| Budget60 per focus |1,126|360|707|5/14|
| Budget80 per focus |1,553|412|766|6/14|
| Budget120 per focus |2,347|480|884|11/14|

These omit incident expansion and are **not** recall measurements for the actual historical796. Actual shortlist coverage is8/14, partly aided by incident expansion. The scenarios show why simply deleting object slots or raising K is an expensive incomplete remedy. Relative to current base744, budget120 adds1,603 unique candidate decisions; unqualified routing would add roughly one S2 request per newly processed pair, S1 batched requests, and unknown P4 cost. Exact dollars/semantic yield cannot be predicted without new inference, which was not authorized.

Literal cosine Recall@K per selected claim can be reconstructed, but the corpus has multiple focus queries, per-object diversity, quotas and incident expansion. A single pooled Recall@K number would conceal those mechanisms. The per-case channel ranks and the above source-backed shortlist coverage are the supported measurements. Kind coverage in actual shortlist: supports5/9, duplicates1/2, derived_from1/1, extends1/1, supersedes0/1. Mixed shortlist6/12 selected; English shortlist2/2 selected. These are raw counts in a curated provisional reference, not population recall.

## E. Drex S1 and Muse S2

Drex's784/796 no_relation decisions and mean reported confidence .944069 are observations, not proof of poor calibration. The candidate set includes many unrelated pairs; confidence calibration requires independently adjudicated correct/incorrect outcomes across confidence bins. All796 carry no qualified calibration and route to S2. There is no evidence that high confidence suppressed S2 or directly caused a lost relation in this run.

The adapter maps each question by `q{index}` to that input's candidate ID. It validates model identity, answer cardinality, unique keys, allowed choice, probability-key coverage, approximately unit probability sum and the chosen winner. It does not assume response object iteration order. The strict schema supports all seven kinds and their directions. The reported confidence is a separate provider field, not necessarily the selected probability or a calibrated correctness estimate. No mapping/schema failure is observed in the completed796 records. Raw Drex wire responses and internal model reasoning were not retained, so an independent reparse of every raw response is unavailable.

Prompts include full original bodies, both selected projections, direction criteria and unrelated positive/negative examples. There are examples for supports, extends, derived_from, depends_on and supersedes, not a uniformly negative examples list. The instruction even prefers supported indirect predicates. There is no source-backed demonstration that the examples caused the no_relation rate. Batches of up to three may affect a model; without paired same-candidate single/batched retained runs, a batching causal effect cannot be measured. No new prompt optimization or experiment was performed.

Transitions, independently re-counted:

- S1 positive12: five preserved exactly, five changed to another positive primary label/direction, two rejected by S2.
- S1 negative784:762 remained no_relation,21 became positive, one abstained.
- S2 positives:20 supports, six extends, three depends_on, one derived_from, one duplicates.
- The12 S1 positives include the ledger duplicates, build support and offline contradiction. S2 is therefore not simply recovering a graph S1 refused to recognize.

All21 promotions are reviewed individually in s1-s2-review.md and the full source-pair P4 dossiers. The examples show both useful inference and speculation:

| Case | Drex → S2 | Source-backed assessment |
|---|---|---|
| P07 (28.2,26.1) | no_relation → supports | Experiment's local-only passes materially justify clean-checkout checks. A defensible S1 false negative outside the14-case shortlist; P4 unlinked subject is questionable. |
| P14 (9.2,7.1) | no_relation → duplicates | Graph-link validity is not memory-entry validity. S2 false equivalence; native refusal is appropriate. |
| P26 (25.2,21.1) | no_relation → supports | Trace retention is not evidence of authorization. Speculative positive. |
| P27 (8.4,26.1) | no_relation → extends | Build tests are not a refinement of “search hit does not establish dependency.” Speculative positive. |
| P18 (2.2,1.1) | duplicates → extends | Source one-owner requirements strongly support duplicates; P4 independently reads duplicates. S2 changes a defensible S1 result. |
| P17 (12.1,11.1) | contradicts → depends_on | Offline-opening requirement is not the prerequisite for an online-check prohibition. S2 direction/role error; contradiction scope requires owner ruling. |
| P19 (27.1,28.1) | supports → derived_from reversed | Explicit decision lineage makes S2 correction defensible; citation failure blocks native acceptance. |

Within the14 provisional supported cases, eight reached S1: six have the reference kind/direction, two use supports where lineage/refinement is the reference. All eight were already S1-positive. S2 matches seven of eight; it corrects the lineage/refinement cases and changes the ledger duplicate to extends. This is a selected source-backed diagnostic subset, not an unbiased evaluation of either model. Among six retrieved negative controls, S1 returns no_relation for all six; S2 makes five positive and leaves one negative. The two unselected negative controls cannot assess classification.

Thus S2 demonstrably introduces some speculative positives and corrects some primary-kind errors. Its21 promotions are **not21 measured false negatives recovered**. Two of the four native grounded cases came from promotions, but those are precisely the experiment-origin cases requiring independent primary-kind review. The all-case review supplies the distinctions; no aggregate improvement claim is justified by model agreement alone.

A systematic Drex rejection of correct relations is **not established**. There is at least one source-backed negative example P07, and other disputed omissions need review. The most obvious missing bilingual relations never reached Drex. Confidence reliability, per-language classifier accuracy and batching effects remain unmeasured, not assumed defective.

## F. All P4 outcomes: why four ground

The31 source-pair dossiers are the case-by-case forensic deliverable. Each contains the original two bodies, stored claims, S1 classification/confidence, S2 classification/reading, exact proposed/final evidence, retained P4 assessment/proof, native reason/status and an explicit source-backed causal judgment. Invalid P19 is marked unavailable at the P4 reading/proof level; no missing response is invented.

Native acceptance is conjunctive: exact citations and revision binding; matching independent primary label/direction; compatible semantic reading; roles; modality equality to projections; applicable conditions; linked subjects; required rival exclusions; relation-specific deterministic guards; and verifier qualification for Trusted publication. Proof cannot manufacture a relation. Even a source-supported relation may remain diagnostic Suggested because one of these obligations is unproven.

### Seventeen ambiguous_primary records

The retained evidence separates mechanisms:

- **Unlinked or uncertain subject in12/17:** P02,P03,P04,P07,P09,P11,P14,P15,P23,P28,P30,P31. Some are justified distinct-subject refusals; others are pronoun/topic resolution failures. A shared word is not sufficient to override them.
- **Unresolved required rivals in6/17:** P06,P11,P14,P17,P22,P30. These overlap the subject group. All three S2 depends_on proposals fall here. The prerequisite-role choices often confuse a policy, a test result and a necessary condition.
- **Strict refinement compatibility in two cases:** P13 andP16. Both have same-referent proof and excluded rivals, but native comparison requires identical modality/polarity/epistemic status and a token-prefix predicate match. P16 compares Bulgarian “минаха…” with English “revealed…”: a valid translation/report refinement cannot pass that lexical condition. P13 additionally has assertion/requirement mismatch and actor ambiguity.

These17 are not17 model refusals of valid edges. P14 is a false duplicate, P03 a false refinement, several evidence-to-policy pairs do not establish the target's subject or condition, and P06/P11/P17 have genuine or erroneous necessity hypotheses. P07 andP16 illustrate why “ambiguous” is also not proof that the underlying relation is false.

### Nine semantic_interpretation_mismatch records

Seven have a different coarse primary outcome from S2: P05 no positive predicate, P08 extends, P12 depends_on, P18 duplicates, P24 extends, P26 no_relation, P27 no_relation. Some blind corrections are good (P18,P26,P27); some are new model errors (P12,P24); some remain disputed.

**Two cases, P21 andP25, retain the same supports kind and direction but differ only in observation-vs-rationale reading.** `verification::assess` treats any different `Link` enum as a conflicting interpretation except the two equivalent dependency formulations. `ObservationBearsOnSeparateProposition` and `RationaleBearsOnSeparateProposition` both map to supports, yet their difference forces Suggested `semantic_interpretation_mismatch` before proof acceptance. P25 has an explicitly linked subject and all retained rivals excluded; P21 also reports unlinked subject, so the finer-grained hold is not its only obstacle.

That is a confirmed native contract behavior affecting two otherwise label-agreeing cases. Treating empirical evidence and rationale as interchangeable would change interpretation policy. It is **not** safe to silently delete the hold during this audit. A narrowly scoped decision about semantic equivalence of those links, with source-role/proof regressions, is warranted. P25 also illustrates P1's rationale-vs-observation representation ambiguity.

### Four grounded records

P20 (moved-source refusal → cached permission rule) andP29 (author-tree-only passes → clean-checkout requirement) have defensible supporting evidence. P01 (experiment finding → claim about a decision's origin) andP10 (experiment rationale → explicitly derived template decision) require review: existence of a finding does not by itself establish causal origin, and explicit lineage may outrank supports. Native role/proof agreement can still be semantically contestable.

Grounded acceptance is4/31 (12.9%) of proposed positives; valid accepted assessment records30/31; Suggested publication30/31. These denominators answer different questions. Zero Trusted is expected with this unqualified same-model S2/P4 diagnostic verifier and is not a semantic failure rate.

### One invalid_citation

P19's source-backed lineage proposal is Deferred. Its candidate/run/attempt and usage failure survive, but the invalid verifier raw response does not. Exact evidence on the proposal is valid; this does not prove the returned P4 slot or span was valid. The failure could originate in model selection or adapter construction; retained evidence cannot distinguish those causes. No native citation-validator bug was demonstrated and no gate was weakened.

### Contract verdict

The proposal path is permissive about storing uncertain hypotheses: both ambiguities and disagreements remain Suggested. The acceptance path is intentionally restrictive. It is correctly containing several false positives, but it also conflates semantic uncertainty, proof insufficiency, projection incompatibility and fine-grained interpretation disagreement in user-facing outcomes. Four grounded does not reduce to a single overly harsh verifier. The appropriate response is better per-gate observability, faithful selected propositions and targeted evaluation, not broader acceptance.

## G. Ontology consistency and quality measurement

The seven relation names and main directions are consistent across ontology.md, ontology.rs, Drex choices, S2 reading links, P4 rubric and native endpoint mapping:

- extends: refinement → base; supports: evidence/rationale → justified proposition.
- derived_from: formed conclusion → originating premise; depends_on: dependent → necessary condition.
- supersedes: replacement → displaced governing position; contradicts: symmetric shared-world incompatibility.
- duplicates: symmetric material equivalence, not thematic similarity.

The observed problems mostly concern applying these predicates rather than contradictory top-level definitions. Important finer contract constraints go beyond a label: exact projected modality and lexical predicate-prefix equality for extension; matching P4 `Link` enum; required distinction among rivals; and negative dependency review. The conservative lexical guard is documented in ontology.md, including its ability to defer translations. That is a restrictive CGv2 design tradeoff, not an undiscovered parser exception.

Examples expose ontology application errors: P18 supports duplicates more than extends; P17's evidence is about incompatible offline/online policies, not a prerequisite event; P12 makes a refusal test the prerequisite of permission; P10/P19 show supports vs explicit formation lineage. P14 proves duplicate-topic confusion can persist across both S2 and blind reading. These are concrete regression cases for any future fix.

No statistically meaningful classifier precision, recall, direction accuracy, false-positive rate or false-negative rate is claimed. The reference is curated, small and not independently human adjudicated; classifying the remaining negatives with another model would not make them ground truth. Supported diagnostic measurements are:

| Measurement | Raw result / meaning |
|---|---|
| Actual candidate coverage |796/5,999 eligible claim pairs;284/780 idea pairs. |
| Provisional supported-shortlist coverage |8/14 claim judgments;4/9 idea pairs have Suggested edges. Not corpus recall. |
| Expected-kind S1 agreement in selected supported cases |6/8; all8 S1-positive. No measured no_relation miss in this narrow subset. |
| Expected-kind S2 agreement in same subset |7/8. Wrong-primary duplicate accounts for remaining case. |
| Retrieved negative controls |6/8 controls retrieved; S1 negative6/6; S2 negative1/6 and positive5/6. Curated hard negatives, not a population FPR. |
| Supported-shortlist correct-kind proposals |Six Suggested, one correct-kind Deferred, one wrong-kind Suggested, six absent. |
| Grounded-shortlist acceptance |2/14 supported cases grounded with reference kind;12/14 not grounded, for different reasons. |
| Whole-run native P4 acceptance |4/31 grounded;17/31 ambiguous;9/31 interpretation mismatch;1/31 invalid citation. |
| Trusted/Verified |0; expected qualification outcome, separate from grounded diagnostic acceptance. |

A direction-accuracy percentage would hide primary-kind disputes and selected-case bias. Exact directional examples are preserved in the reference and P4 dossiers. Language table in sectionD measures retrieval opportunity and observed prediction counts, not semantic correctness by language.

Raw predictions (796 pairs), diagnostic Suggested proposals (30 rows), native grounded diagnostics (four rows), and Trusted/Verified relationships (zero) must remain four distinct layers in reporting and UI. Connections consumes native CGv2 pages, maps endpoint roles and filters Suggested/Verified. The native mapping also downgrades diagnostic Verified to Suggested defensively. The Home/idea legacy index limitation documented in the prior run is confirmed in code: legacy-only counts do not imply lost CGv2 edges. This audit did not operate or change the live UI; the saved restart/UI evidence was checked alongside current storage and projection code.

## H. Ranked root causes and minimum remediation

Impact counts below overlap. They must not be summed into an invented number of recoverable edges. Expected improvements describe a specific opportunity; no paid semantic result is predicted.

| Rank / severity | Category and evidence | Demonstrably affected cases / stage | Smallest fix and expected improvement | Cost / complexity / regression risk |
|---|---|---|---|---|
|1 / High|Retrieval design: semantic-only bilingual candidates suppressed by fused lexical votes; object nominations not expanded; pooled quota loses semantic rank1. Native replay reproduces named omissions.|Six provisional supported claim pairs / five idea pairs absent before S1. 62/3,068 mixed pairs selected overall.|Evaluate a bounded per-focus-claim semantic reservation and separate object nomination from classifiable budget. Convert strong object nominations into a bounded claim plan. Preserve unrelated negatives and cost guards.|Medium implementation/evaluation; inference spend only after authorization. Raising K alone is costly. Risk: lower precision and extra calls; require mixed-language hard negatives and capped delta comparisons.|
|2 / High|Model/ontology application: speculative S2 positives and incorrect primary roles, contained by P4.|All31 reviewed; at least P02,P03,P05,P14,P24,P26,P27 unsupported under source review; P12/P17/P18 show wrong primary/role behavior.|First owner-adjudicate dossiers, then add frozen regression cases. Only then consider narrow role/prompt changes. Benefit is fewer misleading Suggested proposals, not more raw links.|Low case preparation, medium model qualification. Risk: overfitting to40 ideas; hold out cross-language paraphrases and negative controls.|
|3 / Medium–High|P4 reasoning and native policy granularity: subject linkage errors, observation/rationale mismatch, lexical refinement gate.|P07/P12/P21/P25 candidate-specific model/gate issues; P16 clear lexical hold. P13 ambiguous. Two same-label Link mismatches confirmed.|Expose exact failing proof obligations. Evaluate normalization of equivalent supports readings as an explicit versioned policy decision; source-aware refinement validation must still retain positive proof requirements.|Low observability, medium narrowly scoped contract work. Risk high if guards simply removed: false equivalence and supports/lineage confusion are present in same run. No automatic trust gain.|
|4 / Medium|P1 representation defects: altered conditional force, unsupported existential rewrite, sparse antecedent context, extra title claims.|Concrete examples in ideas5,10,20,26,27,34;34.3 loses faithful rationale endpoint. No exact count of downstream edges solely caused by P1 established.|Build source-preserving extraction checks and regressions for concessive/temporal/necessary distinctions; keep compound qualifier context; explicit antecedent context. Preserve old projections/history and version any corrected extractor.|Medium; paid re-extraction requires authorization. Risk: changed IDs, alignment and new candidate volume. Benefit clearer comparisons/proof, not guaranteed additional correct edges.|
|5 / Medium|Historical execution artifact plus incremental-completeness gap:39 frozen plans retain incomplete projection/vector coverage after recovery.|39 plans; recovered source omitted from their original claim queries. No supported edge proven lost solely by freshness; named restart gap survives current replay.|Append a separately versioned discovery delta when projection/vector frontier advances. Never overwrite historical plans or blindly retry uncertain requests. Keep pair-stage reuse and budget/consent rules.|Medium–high scheduler/state work; regression risk duplicate spend and endless discovery loops. Test no duplicate dispatch and no regeneration on unchanged frontier.|
|6 / Medium|Missing observability: discarded ranking hits, raw invalid response and per-gate rationale are absent.|Cannot reconstruct original discarded ranks or exact offending P19 citation; cannot attribute model vs adapter for that case.|Persist bounded project-scoped rank/channel selection traces, source frontier fingerprint, rejected response/schema diagnostic and specific native proof gate IDs. Respect source sensitivity and existing redaction/retention model.|Low–medium implementation/storage; risk exposing source payloads if logged indiscriminately. No direct semantic edge improvement; removes uncertainty before model changes.|
|7 / Low semantic impact|UI projection mismatch and multiplicity: Home legacy count vs CGv2 Connections.|30 Suggested rows over13 idea pairs; legacy neighborhood empty; no persisted graph loss.|Report proposal/idea-pair/grounded/trusted counts separately and align intended counter surfaces in separately scoped UI work.|Low–medium UI work; avoid merging trust categories or hiding disputed proposals.|

Confirmed implementation behavior should not be mislabeled uniformly as correctness bugs. The freshness gap and object-to-claim discovery disconnect are correctness/completeness defects relative to robust incremental discovery, but their current bounded-coverage contract is explicit. Exact Link and predicate-prefix holds are policy choices with demonstrated false-negative pressure. Model role mistakes are distinct from parser bugs. **No new unequivocal unsafe parser/storage correctness bug was found that could be patched without a policy/state-design decision.** Accordingly no production fix was slipped into this forensic audit.

The smallest effective sequence is: (1) owner-adjudicate this source-backed packet, particularly scope/lineage disputes; (2) add bounded per-gate/ranking/freshness observability and offline regressions; (3) fix candidate admission with a tightly bounded discovery-only comparison; (4) implement append-only freshness deltas; (5) repair proven extraction conventions; (6) qualify narrow classifier/P4 changes against held-out cases. Trusted qualification remains unchanged throughout. A broad router/verifier/ontology redesign belongs to CGv2.5.

Suggested owner review priority: R01/R12 and P13 for equivalence/refinement; R14 for supersession; R03/R04/R13 for omitted empirical support; P17 for prior-authentication scope; P01/P10/P19/P31 for causal lineage; P25 for observation/rationale compatibility. Every case has exact source snapshots and retained decisions. Owner acceptance should precede representing any shortlist as a benchmark.

## I. Reproduction and validation

See [offline harness instructions](../../../../tools/cg2_semantic_audit/README.md). It opens the supplied database read-only, refuses to replace an existing snapshot, extracts only this project, and compiles the unchanged native ranker without any provider. It never opens the app or resumes its worker.

Checks completed for this audit:

- SQLite backup/read-only integrity and source-to-TSV equality.
- 267 P1 spans and105 relation spans checked as exact UTF-8 slices; no mismatch.
- 796 distinct selected candidate IDs and796 distinct unordered claim-ID pairs; no hidden directional duplicate count inflation.
- Current plan accounting:796 new observations +305 cached negatives +18 shared references =1,119 nomination instances.
- Native ranker compiled offline; both existing ranker unit tests passed (2/2). No app logic changed, so no unrelated full application test suite was repeated.
- Selection-loop reproduction matches native default selections for all 40 current focuses before using alternative budgets. Scenario metrics and all 780 pair rows are machine generated.
- Original corpus, generation ledger, archived report/artifact hashes and this audit's export hashes retained. No live writes or inference were used for validation.

Limits: no independent human adjudication, no raw invalid P4 payload, no original discarded rankings, no paired batch experiment, no calibrated confidence labels, and no exact chronological simulation of incident-edge expansion. These limit precision/recall and causal impact estimates; they do not prevent establishing the retrieval selection loss and individual contract/model failure mechanisms.

## J. Explicit verdict

1. **Is the corpus truly rich?** It has meaningful clusters and at least14 source-supported claim judgments over nine idea pairs in this review, but no defensible basis for calling all 40 densely interrelated. Topic overlap is much broader than valid ontology predicates.
2. **How many defensible relationships are missed?** At least six provisional supported claim relations across five idea pairs never reach S1. Of14 shortlisted judgments,12 are not grounded with the reference kind; that broader number includes hypotheses already visible as Suggested, one Deferred citation failure and one wrong-primary proposal. These are different loss definitions. A complete owner-validated total remains unknown.
3. **Is P1 losing crucial meaning?** Yes in specific selected propositions/metadata:34.3's rationale rewrite,20's missing standalone accounting assertion, conditional-force and antecedent issues. Full source bodies remain available, so this is not universal irreversible text loss and is not demonstrated as the dominant missing-edge cause.
4. **Is retrieval excluding relevant claim pairs?** Yes. Native replay shows semantic ranks1–3 can be discarded by fused ranking/quota selection while the object pair is selected. Six source-supported candidate losses are identified. This is the leading demonstrated pre-classifier bottleneck.
5. **Is Drex systematically rejecting correct relations?** Not established. It misses the defensible P07 support and may miss other disputed cases; the strongest absent bilingual pairs were never evaluated. All eight selected supported-shortlist cases are S1-positive. High confidence alone is not measured miscalibration.
6. **Does S2 speculate?** Yes. Several promotions assert equivalence, refinement or support across distinct subjects or conditions. It also corrects primary kinds. Neither21 promotions nor31 positives is an accuracy metric.
7. **Why only four grounded?** Several proposals are false or ambiguous; proof subjects/rivals remain unresolved; two refinements hit conservative native compatibility; nine readings mismatch, including two same-support-label observation/rationale mismatches; and one citation fails. Same-model qualification additionally keeps all acceptances diagnostic. Two of the four acceptances still need independent semantic review.
8. **Which implementation issues precede reliability?** Candidate budget/semantic quota/object-to-claim disconnect, append-only frontier freshness, explicit extraction context/conditional conventions, exact failing-gate observability, and reviewed treatment of semantically equivalent proof readings. No missing-response, ID-mapping, SQLite publication or citation-validator bug is demonstrated.
9. **How much improvement fits CGv2?** All six named pre-S1 supported losses are addressable without adding ontology kinds, but discovering them does not guarantee classifier/P4 acceptance. Narrow extraction, discovery and proof-contract work can improve correctness/completeness inside CGv2. Offline budget120 raises current base shortlist selection from4/14 to11/14 at3.15× unique pair work, illustrating opportunity and cost, not a promised graph result. A precise end-to-end gain requires owner adjudication and separately authorized, bounded validation; wholesale redesign is unnecessary to demonstrate the first improvements and should remain separately scoped.
