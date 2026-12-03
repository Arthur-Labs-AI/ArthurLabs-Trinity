# CGv2.5 reasoner semantic remediation: campaign predeclaration

Written and committed **before any dispatch**. The evaluation set, the batching groups and both prompts are frozen. Their hashes are below, and full prompt text and schemas are in `prompts-predispatch.json`. The prompt is not modified against these cases after dispatch.

## Frozen inputs

| Artifact | SHA-256 |
|---|---|
| `eval-cases.json` (56 cases) | `281627f5f2605eda30ff04a2c836c3e0e57a202688ab5a7c2c29eaf7d261e100` |
| `batch-groups.json` (4 groups) | `faa0b7e637c8e38aa420a25561b77566ade338313289d433dda97cdf5fd0c7f7` |
| v1 system prompt (`cg25.reasoner.1`, as qualified) | `5ef93047fc0e…` (full digest in `prompts-predispatch.json`) |
| v2 system prompt (`cg25.reasoner.2`) | `179969079eeb…` |

**Case groups:**

| Group | Cases | What it contains |
|---|---|---|
| Edit cycles | 3 | EC2, EC4 (draft), EC4-orig |
| Context counterexamples | 15 | EN, BG and EN↔BG. The same key sentence with surroundings that change whether supersedes or contradicts is justified. Includes draft-extends, reported versus measured, conditional versus unconditional. |
| Negative controls | 8 | All 8 original, at proposition level where the reference index maps to a sentence |
| Positive controls | 7 | R01, R02, R03, R05, R07, R08, R14 |
| Ontology confusion | 6 | R12, R13, R17, R18, R19, R20 |
| False Grounded | 2 | G10–13 with the target governing-rule citation required; G07 / R16 |
| Held-out | 13 | Paraphrase EN↔BG, extends, depends_on and helpful-not-dependent, derived_from, supports, observation versus rule, hard negatives, implicit dependency, scope exception, supersession versus observation |
| Multiple relations | 2 | Two or more relations on different proposition pairs |

## Finite execution scope (predeclared)

| Phase | Requests | Content |
|---|---|---|
| Primary | 112 reasoner | 56 cases × {v1, v2}, one partner per request |
| Stability | 30 reasoner | 15 context cases × {v1, v2}, repeated once |
| Batching | 54 reasoner | 4 groups × {v1, v2} × batch sizes {4, 2, 1} |
| Targeted blind Drex | ≤ 12 Drex | One classification per v2 primary relation (first cited segment pair), batch 6, without the reasoner's label. No retries of disagreements. |
| D8 live confirmation | ≤ 25 Drex + ≤ 4 reasoner | One single-idea edit on the run-2 profile with the corrected build; checks completion status |

**Totals:** 196 reasoner requests (enforced by the harness through `ARTHUR_CG25_SEM_EXPECTED=196`), about 37 Drex requests, and 0 embedding requests for the campaign.

Providers and limits: Muse at concurrency 8, Drex at 3 with 110 RPM pacing and batch 6. No new provider. No higher quotas. Every response and every accounting record is preserved: the raw model JSON, the validated outcome and tokens per request.

## Evaluation criteria (predeclared)

1. **Relation correctness, per case and contract.**
   - *Correct:* an accepted kind and direction is proposed, or nothing is proposed when none is accepted.
   - *False positive:* a forbidden kind is proposed, or a relation appears where none is accepted. Negative controls use the proposition-level rule.
   - *Wrong kind or direction:* a relation is proposed, but not an accepted one.
   - *Missed:* nothing is proposed although a relation is accepted.
   - **Owner adjudication cases (EC2, R16/G07, R19, R17) are reported but not scored.**
2. **Context sensitivity.** For each pair of context variants, both variants must be correct. The draft, hypothetical, historical, rejected and conditional variants must not receive the forbidden kind.
3. **Evidence.** Where `must_cite` is set, the cited target must include the required sentence (supersession endpoints). Forbidden proposition pairs must not be cited by a relation.
4. **Stability.** Agreement between repeat runs of the context cases, per contract.
5. **Batching.** Per partner, compare kind, direction and cited segments across batch sizes 1, 2 and 4, and count missed relations and no_relation decisions. Latency and tokens are compared per partner.
6. **Targeted Drex.** The rate of compatible votes on v2 relations, and whether a compatible vote predicts correctness on scored cases. Request volume and latency are reported.
7. **Performance.** Per-request input and output tokens and latency, v2 against v1, with batch and partner count held equal.

**Decision rule (predeclared).**
- v2 becomes the recommended default only if, on scored cases, it reduces false positives and context errors without reducing correct positives by more than one case, and keeps output tokens within +40% and latency within +30% of v1.
- Batching is reduced only if batch 4 loses relations or correctness against batch 1 on at least two partners that batch 1 judged correctly.

## Pre-dispatch root-cause findings (offline)

See `ANALYSIS.md` in this folder.
