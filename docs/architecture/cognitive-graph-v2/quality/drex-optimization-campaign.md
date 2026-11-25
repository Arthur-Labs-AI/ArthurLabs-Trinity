# Drex System One optimization campaign

The selected Drex Max v1.1 contract scored **90/98 exact (91.8%)** on development and **29/32 exact (90.6%)** on fresh Bulgarian and English validation. The corresponding baseline scores were **55/98 (56.1%)** and **16/32 (50.0%)**. Exact means relation kind and direction. The selected prompt was frozen before either fresh comparison ran.

## Contract investigation and change

The baseline sent a `v1/systemone` request with the original source bodies, claim projections and named A/B keys in `state.q0`. One `choice` question supplied 14 generic criteria. Directional criteria described generic “source” and “target” roles, then appended “A is source, B is target” or the reverse. The English and Bulgarian development fixtures deliberately used literal projections, with qualifiers in the text and generic metadata.

The parser maps each wire choice to the named kind and direction directly. Its fixture traverses all 14 keys. In the original benchmark all six correctly named `extends` results had already selected the reverse wire key before parsing. The revised trials kept that parser, choice set and source state fixed. Both role-based variants got all ten development refinements right. This isolates the gain to the prompt contract as a whole. The experiment did not separate the effects of instructions and the criterion text.

The selected native descriptor is `drex.systemone.examples.2`. [Native instructions, criteria and example text](../../../../apps/arthur/src-tauri/src/providers/graph_drex.rs)

- The instructions identify A and B by their state keys, tell the model to read the selected assertion against the original sources, preserve qualifiers and assess kind before matching roles.
- Each directed criterion names the actual endpoints in their canonical roles. For example, `extends_a_to_b` starts with “A is the more specific version; B is the broader base.” `extends_b_to_a` exchanges those roles. The other criteria name governed outcome and prerequisite, conclusion and originating premise, new and retired rule, or evidence and the distinct supported proposition.
- The symmetric criteria distinguish mutual implication from shared wording and require contradiction within overlapping scope and semantic force. The directed criteria distinguish refinement, evidence and inference lineage, enforce necessity in the prerequisite direction, and require explicit displacement for supersession.
- The concise examples illustrate both clear positives and hard boundaries. The roles-only arm excluded these examples. Adding them improved a single development item involving an attributed rumor. That difference is too small to infer an independent general benefit from examples.
- One named joint choice preserves a single coherent kind and direction distribution. Separate kind and direction questions would be independent answers over shared state, with the possibility of incompatible outputs. This campaign compared two prompt formulations on the same joint schema. It did not run a separate-question arm. [Drex question schema](https://console.nace.ai/docs/drex/guides/questions) · [Drex state schema](https://console.nace.ai/docs/drex/guides/state)

## Paired measured results

| Input | Prompt | Exact | Kind only | BG exact | EN exact | Direction given matched directional kind | Median latency |
|---|---|---:|---:|---:|---:|---:|---:|
| Development | Original baseline | 55/98 | 63/98 | 25/48 | 30/50 | 17/25 | 526 ms |
| Development | Role criteria | 89/98 | 89/98 | 41/48 | 48/50 | 47/47 | 521 ms |
| Development | Roles and examples | 90/98 | 90/98 | 41/48 | 49/50 | 47/47 | 565 ms |
| Fresh | Baseline | 16/32 | 20/32 | 10/16 | 6/16 | 7/11 | 482 ms |
| Fresh | Roles and examples | 29/32 | 29/32 | 15/16 | 14/16 | 18/18 | 537 ms |
| Fresh swapped | Baseline | 13/32 | 17/32 | 8/16 | 5/16 | 3/7 | 543 ms |
| Fresh swapped | Roles and examples | 30/32 | 30/32 | 15/16 | 15/16 | 18/18 | 525 ms |
| Archived native P1 | Baseline | 1/4 | 2/4 | 1/4 | — | 1/2 | 490 ms |
| Archived native P1 | Roles and examples | 3/4 | 3/4 | 3/4 | — | 3/3 | 502 ms |

The development selection rule preferred exact score and used fewer examples as the tie-breaker. Compared with the 98-case historical baseline, the selected prompt corrected 36 cases and regressed on one, `seed-38` (evidence reported by a controlled measurement was misread as refinement). The fresh comparison recovered 13 cases and lost zero. The 32 [fresh Codex-authored references](drex-optimization-validation.tsv) were frozen in `3dc61cf` before dispatch. They are AI-reviewed development references. The swap arm reuses these families and exercises orientation rather than increasing the independent sample. The selected prompt was consistent on **31/32** swaps, including all 20 directional and eight symmetric references. Both orientations were exact on 29/32 families, compared with 11/32 for baseline. Consistency can include a repeated semantic error.

### Exact performance by reference kind

| Kind | Development baseline | Roles | Roles + examples | Fresh baseline | Fresh selected | Fresh selected kind precision / recall |
|---|---:|---:|---:|---:|---:|---:|
| duplicates | 10/10 | 10/10 | 10/10 | 4/4 | 4/4 | 4/4 · 4/4 |
| extends | 0/10 | 10/10 | 10/10 | 0/4 | 4/4 | 4/5 · 4/4 |
| depends_on | 4/10 | 10/10 | 10/10 | 2/4 | 3/4 | 3/3 · 3/4 |
| contradicts | 10/10 | 10/10 | 10/10 | 4/4 | 4/4 | 4/5 · 4/4 |
| derived_from | 0/10 | 10/10 | 10/10 | 0/4 | 4/4 | 4/4 · 4/4 |
| supersedes | 8/10 | 10/10 | 10/10 | 3/4 | 4/4 | 4/4 · 4/4 |
| supports | 5/10 | 7/10 | 7/10 | 2/4 | 3/4 | 3/3 · 3/4 |
| no_relation | 18/28 | 22/28 | 23/28 | 1/4 | 3/4 | 3/4 · 3/4 |

### Fresh selected confusion matrix

Reference rows and predicted columns show kind counts.

| Reference ↓ / prediction → | duplicates | extends | depends_on | contradicts | derived_from | supersedes | supports | no_relation | uncertain |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| duplicates | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| extends | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| depends_on | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 1 | 0 |
| contradicts | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 |
| derived_from | 0 | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 |
| supersedes | 0 | 0 | 0 | 0 | 0 | 4 | 0 | 0 | 0 |
| supports | 0 | 1 | 0 | 0 | 0 | 0 | 3 | 0 | 0 |
| no_relation | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 3 | 0 |

## Remaining errors and selective routing

Roles and examples missed five development negatives. The sufficient-trigger pair `add-43` was treated as supporting evidence even though the other claim reports no outcome. `seed-56` and `seed-53` were marked duplicate despite different subjects or non-equivalent quantification. `seed-47` and `add-55` were called contradictions despite distinct proposed dates or attributed speech. The three missed positives, `add-41`, `seed-38` and `seed-41`, all confused evidence with refinement. Roles-only made these same errors and also called a quoted rumor a contradiction on `add-48`.

Fresh `fresh-09` was the sole false `no_relation` among 28 positive references. Its signed inspection sheet remained necessary in both orientations, which the classifier missed twice. The Bulgarian observation in `fresh-28` was classified as refinement in both orientations. `fresh-29` reproduced the reported-speech problem before swapping. All three were below 0.46 confidence. The optimized archived P1 replay recovered the inference, prerequisite and report refinement. It still confused evidence with refinement on `p1-41` at confidence 0.250. The four archive fixtures used saved P6-A native claims, context and exact sources. They include no English cases and support only a limited cross-format check.

| Prompt and input | Correct above 0.80, inclusive | Joint Brier score | Median probability margin correct / wrong |
|---|---:|---:|---:|
| Development baseline | 31/33 | 0.170 | 0.878 / 0.174 |
| Development roles | 57/57 | 0.109 | 0.900 / 0.188 |
| Development selected | 62/62 | 0.081 | 0.922 / 0.343 |
| Fresh baseline | 8/8 | 0.158 | See offline scores |
| Fresh selected | 22/22 | 0.066 | 0.923 / 0.152 |

Offline replay removes only the missing calibration gate for an illustrative raw-confidence threshold, keeps existing semantic holds, and applies the negative-audit probabilities. At 0.80, development has 43/43 gate-eligible correct and an expected 38.75/98 S2 skips (39.5%). Fresh has **14/14 gate-eligible correct** and **14/32 potential skips (43.8%)**, with **18/32 (56.2%)** continuing to S2. The fresh eligible positives comprise four duplicates, four refinements, three lineage, and three support. No fresh negatives cleared this cutoff and the holds. At 0.90 fresh falls to 11/32 potential skips (34.4%). Only one archived P1 case cleared the 0.80 cutoff and holds. These are sample-specific estimates. A positive would still go to independent P4. Actual eligible bypass remains zero without a compatible receipt.

Gather new fully structured P1 cases, especially Bulgarian empirical support, negated necessary conditions and attribution. Keep the existing S2 holds. The evidence supports testing selective behavior on high-confidence classes with more independent data, including difficult true negatives and both endpoint orientations. It does not qualify a cutoff or justify weakening the guards for support, dependencies or negatives.

## Engineering and accounting

Implementation commit `07ff494` makes the selected descriptor the native default and ties payload construction to the descriptor. All 32 final native payload hashes and the descriptor match the chosen live validation operation. The operation binding advanced, so old receipts cannot qualify the new prompt. The adapter and byte/token reservation path are shared by the native classifier and diagnostic harness. The P5 fixture worker still has its intentional cloud-dispatch gate, and the production app has no live CGv2 scheduler. The ontology, Luna responsibilities, embeddings, native evidence checks and lifecycle policy remain intact.

Rust compilation and 134 focused regressions passed, along with the six offline Python fixture tests. The new regression checks all five directional criterion pairs against the parser's wire directions and checks unchanged source-body transport and version binding.

The campaign dispatched **332** Drex-only requests across eight runs. The standing ledger recorded **578,650 input and 146,134 output tokens** and settled **$0.017517** with per-request micro-USD rounding. Published-rate usage before rounding was **$0.01735950**. Balance is **$4.707266**, with zero outstanding reservations. The existing standing ledger handled the complete campaign without a ceiling change. No paid OpenAI requests, private P6-B execution, or product inference activation occurred. [Drex model and pricing](https://console.nace.ai/docs/drex/reference/models)

Local evidence in `.tmp/cgv2-drex-optimization` includes each frozen plan, raw prediction and spend journals, the eight score files with complete confusion matrices and per-kind precision and recall, the routing replays and an artifact checksum manifest. The original Phase 2A journals were preserved.
