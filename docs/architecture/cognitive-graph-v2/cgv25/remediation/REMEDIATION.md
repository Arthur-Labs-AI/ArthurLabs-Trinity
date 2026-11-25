# CGv2.5 final reasoner semantic remediation: report

Branch `codex/cg25-phase1`. Nothing pushed, merged or released.

- **Architecture:** unchanged. There is still one reasoner operation per batch, Drex as the filter and independent vote, and no P1, S2 or P4.
- **Evidence in this folder:**
  - `ANALYSIS.md`: offline root causes, written before dispatch
  - `PREDECLARATION.md`: frozen scope and criteria, committed before dispatch in `be8a377`
  - `campaign/`: all raw answers, scores and meter
  - tools: `build_eval_cases.py`, `reconstruct.py`, `d6.py`, `score.py`
  - harnesses: `cg25_reasoner_semantic_campaign`, `cg25_revalidate_campaign`

## Verdict: supervised demonstration readiness

**READY for a supervised demonstration with reasoner contract v2 as the default, under conditions.**

- High-impact kinds stay Possible without an independent verifier.
- Possible and Agreed are presented as diagnostic.
- Confirmed is assigned only by the user.
- The owner-adjudication cases below are disclosed.
- Production negative routing remains a separate qualification.

**Not yet ready for unsupervised semantic production use.** Explicit exceptions are still read as contradictions (H12), there is one historical-context false positive, owner-review exactness is still low, and no independent verifier exists.

## 1. Root causes

**D9 (context sensitivity).** Input construction, context visibility and partner identity were all correct: the "unapproved draft" and "August route remains in force" sentences reached the model. The cause was a combination of three things:
- The v1 prompt paraphrased supersedes as "explicitly replaces or retires", dropping Ontology v2's *effective time or trigger*.
- The contract had no field for an endpoint's semantic status.
- The model therefore reasoned from the replacement verb.

Batching was not the cause: under v1 the draft supersession appears at batch sizes 1, 2 and 4, and under v2 at none.

**D10 (missed relation, cycle 2).** The complete input reached the model, including the hinted sentence pairs. The predefined expectation asked for a typed relation that Ontology v2 does not define: parallel redaction policies for different artifacts fit none of the seven kinds, and the pair is shown as Related (0.379).

Batching does matter for this pair. As a *single-pair* request, both contracts propose `#23 supports #40`. In batches of 2 or 4, both say unrelated. **Owner adjudication:** is "supports" (shared rationale) acceptable here, or should parallel policies remain Related only? No ontology change was made.

## 2. Reasoner contract changes (`cg25.reasoner.2`, versioned; v1 kept as rollback via `cg25.reasoner_contract: 1`)

- **Semantic status per endpoint**, read from the complete source:
  - force: in_force, proposed_or_draft, rejected_or_retired, hypothetical, reported_opinion
  - type: rule_or_decision, observation_or_result, rationale, plan, question
  - time
- **Instructions** tell the model to read every segment and interpret quotes within the whole source. Supersedes and contradicts are restated from Ontology v2. Concise decision boundaries cover the observed confusions (based on → derived_from; same event with different detail → extends unless fully equivalent; an observation of a rule supports it; helpful ≠ necessary). The model is allowed to return several distinct relations, and judges each partner on its own.
- **The system prompt** appends only the ontology table and its examples, not the P4/S2 operational section.
- **Native status compatibility** (`status_compatible`) is applied to the model's own reading:
  - supersession source in force, target a governing rule
  - contradiction between two commitments in force, of the same type, not historical against current
  - duplicate with the same type and force; extension with the same type
  - support source is evidence or rationale
  - derived_from: decision or inference → premise
  - a depends_on source must not be rejected or hypothetical

  There are no keyword rules, and **a draft can still support, extend, duplicate or depend** (CX6 is correct under v2).
- **Safeguard correction** (both contracts): a supersession no longer requires a non-distinct action, since a replacement prescribes a different action for the same referent. Found in the campaign (CX5-adopted) and applied to the stored answers offline. See §4.
- **Persistence:** the decoded model answer is stored with every request, so failures can be reconstructed.
- **Cost:** output tokens rise only 4%.

## 3. Engineering items

| Item | Result |
|---|---|
| D7 | **Resolved.** Root cause: a cancel while a Drex S1 request is in flight produces an unknown attempt, which is never resent by design, so its idea pair is not reasoned. The test expectation is corrected; a missing relation is allowed only behind an `uncertain` S1 request. Separately fixed a real gap: reasoner mode now escalates shared observations from a re-planned job's earlier S1 answers. Sweep: 0 unexplained failures in 120 cancellation instants (before: 2–6 per sweep). |
| D8 | **Confirmed live** with one edit on the run-2 profile and the corrected build: 9 of 11 touched sources Completed. The other 2 are honestly Partial: they wait on 8 claim pairs left unclassified by the earlier deliberate cancel and kill tests (4 unknown attempts, plus 4 owned by the interrupted source, which ended `failed: attempt_limit`). Recorded as **D11** (open): an explicit retry of that source is needed. |
| O1 | **Resolved.** The Drex timing log writes `queued` before pacing and `dispatch` at the real network send. A test checks that one observed send means one request reached the provider. |
| Baseline | The 8 legacy failures (runtime schema-17 tripwires, pairing-QR crypto) are unchanged and documented separately. Final suite: 1,553 passed. |

## 4. Before/after semantic regression (frozen 56-case set, 52 scored, identical inputs)

| | v1 (qualified) | v2 as dispatched | v2 after safeguard correction (offline re-validation of the same answers) |
|---|---|---|---|
| Correct | 37 | 42 | **43** |
| False positive | 9 | 4 | **4** |
| Wrong kind or direction | 5 | 2 | 2 |
| Missed | 1 | 4 | 3 |
| Correct on positive-expectation cases | 26 | 27 | 28 |
| Context pairs fully correct (8) | 3 | 5 | 5 |
| Repeat stability (15 context cases) | 10 / 15 | 13 / 15 | 13 / 15 |
| Negative controls correct (proposition level) | 6 / 8 | 7 / 8 | 7 / 8 |
| Positive controls | 6 / 7 | 7 / 7 | 7 / 7 |
| Edit cycles (EC4 draft, EC4-orig) | 1 / 2 | 2 / 2 | 2 / 2 |
| Held-out (13) | 10 correct, 2 FP, 1 missed | 11 correct, 1 FP, 1 missed | same |
| Multi-relation cases | M1 found 1 of 2 | **M1 and M2 each found 2 distinct relations** | same |
| Supersession endpoint evidence (G10-13, H13) | governing rule cited in both | governing rule cited in both | same |

**Decision rule (predeclared):**
- false positives and context errors fall ✓
- correct positives do not fall ✓
- output tokens +4% (limit +40%) ✓
- latency +7% (limit +30%) ✓

**→ v2 is now the default.**

On the evidence row: the scorer flagged H13 because the cited target quote "every review went through the cloud model" is a substring of the required sentence rather than containing it. It is the correct governing-rule endpoint, without the cost clause. This is a scorer artifact.

### Context sensitivity (v2)

| Pair | Variant outcomes |
|---|---|
| CX1 (EN gate) | adopted ✓, draft ✓ (v1: draft FP supersedes) |
| CX2 (EN door) | actual ✓, hypothetical ✓ |
| CX3 (EN board) | accepted ✓; rejected: no relation. The case note accepts this, but the strict scorer counts it as missed. |
| CX4 (BG review route) | current ✓; historical **FP**: weak "supports" from "Днес това вече не важи" ("today this no longer applies"), under both contracts |
| CX5 (BG→EN gate) | adopted ✓ after the safeguard correction; draft: **case-design issue**. The relation cites "until then the south gate remains in force" as duplicating "couriers enter at the south gate", a valid restatement, not the forbidden supersession. |
| CX6 (draft extends) | ✓ |
| CX7 (reported versus measured) | ✓ ✓ |
| CX8 (EN→BG conditional) | conditional ✓ (v1: FP), unconditional ✓ |

## 5. Ontology confusion (v1 → v2)

| Case | Reference | v1 | v2 | Classification |
|---|---|---|---|---|
| R07 | supports | extends | **supports** | Fixed |
| H8 (held-out) | supports, not duplicates | duplicates | **supports** | Fixed (observation versus rule) |
| R13 | supports | supports | supports | Correct in both (single-pair requests; the run-2 error was in batched production) |
| R12 | extends | derived_from | derived_from | **Legitimate alternative.** "Because the experiment revealed…" is the ontology's derived_from pattern. Owner adjudication. |
| R20 | depends_on | extends | extends | **Remaining error.** "Only after confirmation" marks necessity. |
| R18 | extends | supports | none (two supports rejected: a rule is not evidence) | Validation correctly blocked a wrong kind; the right kind was not found |
| R19 | extends | duplicates | duplicates | Legitimate alternative. Owner adjudication. |
| R17 | depends_on | extends | none | Unresolved. Owner adjudication. |

Of the 12 disputed owner-review references: R12, R19, R17, R16/G07 and EC2 are adjudication cases; R20 and H12-type scope errors are genuine; the rest agree with the reference.

## 6. Single-pair versus batched (4 groups, identical partners)

| | v1 b1 | v1 b2 | v1 b4 | v2 b1 | v2 b2 | v2 b4 |
|---|---|---|---|---|---|---|
| Per-request input / output tokens | 2,575 / 497 | 2,646 / 692 | 2,798 / 1,137 | 2,658 / 575 | 2,729 / 690 | 2,881 / 1,192 |
| Per-request latency p50 | 6.0 s | 7.1 s | 11.6 s | 7.7 s | 8.2 s | 10.4 s |
| Per-partner tokens (in + out) | 3,072 | 1,669 | 984 | 3,233 | 1,710 | 1,018 |
| Partners with b1 ≠ b4 | | | 4 of 15 | | | **2 of 15** |

- Under v2, batch 4 differs from batch 1 on only two partners. The first is the D10 pair (#23: b1 *supports*, b4 unrelated; owner adjudication). The second is a consent-boundary pair (b1 unresolved, b4 depends_on).
- The draft supersession (D9) is rejected at every batch size under v2.
- **By the predeclared rule, batching stays at 4.** Fewer than two partners lost a correct relation, and batch 4 costs about 3.2× fewer tokens per partner.
- Adaptive batching is not justified by this evidence. The knob `cg25.reasoner_batch` exists if the owner wants batch 1 for D10-type recall.

## 7. Proposition-level Drex agreement (D6)

- **Run-2 production (37 relations):**
  - 9 compatible, 23 Drex no_relation on the cited pair, 5 other kind
  - 0 direction disagreements, 0 different endpoints, 0 missing coverage
  - 20 relations cite multiple segments (granularity)
  - Targeted calls would have added **0** votes there.
- **Campaign (37 v2 relations, single-pair, no prior votes):** 7 Drex requests (batch 6), wall time 4.1 s, p50 1.6 s.
  - 30 compatible, 4 no_relation, 3 other kind.
  - Compatible votes: 27 of 30 relations correct (90%). Without one: 3 of 7 correct (43%).
  - So the vote is informative. In production, though, the reasoner nearly always cites already-scored pairs.
  - **Not enabled by default.** It is available for cases where the reasoner cites pairs Drex never scored.

## 8. Historical false Grounded

| Case | Now (v2) | Classification |
|---|---|---|
| G10, G13 | supersedes citing the actual August routing rule (not its effects); Possible only, as high-impact | **Corrected relationship between valid propositions** (matches G12/R14) |
| G07, G08, G09 / R16 | The cold run proposed a contradiction on the opening rules (valid propositions). In the campaign v2 proposed it, and v1's scope safeguard rejected it (`contradiction_disjoint_scope_or_conditions`). | **Genuinely unresolved:** owner adjudication (R16) |
| EC4 (draft) | No supersession (v1 re-proposed it) | **Fixed (D9)** |

## 9. Cost, requests and performance

| Item | Value |
|---|---|
| Campaign | 196 reasoner + 7 Drex requests: exactly the predeclared plan. 506k input / 129k output tokens. **USD 0.077** reported, 0 unresolved. |
| D8 live check | 12 Drex + 1 reasoner request (within the predeclared ≤ 25 / ≤ 4) |
| v2 against v1, equal batch | input +3%, output +4%, latency p50 +7% (single pair), −10% at batch 4 |
| Cold start (projection) | The reasoner is not the bottleneck (Drex was at 90% in run 2). Reasoner busy time rises about 5%, so about 114–118 s is expected. Not re-measured, as instructed. |
| Incremental edits | 1–3 reasoner requests per edit; about +0.5 s each at v2's latency |
| Mandatory calls | Unchanged: no second LLM call, no P1/S2/P4, no new provider |

## 10. Remaining owner-adjudication cases

- **EC2 / D10:** parallel redaction policies. Related only, or "supports"?
- **R12, R23–R25:** derived_from (decision explicitly formed from a finding) against extends/supports.
- **R16 / G07–G09:** contradiction between the offline demo baseline and the cold-start online check for the same profile.
- **R19:** duplicates against extends (#21/#22).
- **R17:** depends_on against supports/extends (#3/#32).
- **R18:** extends direction.
- **CX5-draft (case design):** a restatement of the current rule inside a draft is a valid duplicate. The frozen case was too strict.

## 11. Remaining defects and requirements

| ID | Item | Status |
|---|---|---|
| S1 | Explicit exceptions read as contradiction (H12; both contracts) | Open: semantic |
| S2 | Weak support from a "no longer applies" sentence (CX4-historical) | Open: semantic |
| S3 | depends_on recall where necessity is marked by "only after" (R20); H2 missed | Open: semantic |
| D11 | A source that hits the attempt limit after cancel plus crash leaves neighbours honestly Partial until it is retried | Open: engineering (retry exists) |
| Verifier | An independent high-impact verifier (another model family) is still required before contradicts, supersedes or depends_on can be Agreed | Required |
| Adjudication | Human adjudication of the reference set and of §10 | Required |
