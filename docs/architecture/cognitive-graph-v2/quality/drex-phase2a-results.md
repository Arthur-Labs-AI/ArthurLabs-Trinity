# Drex Phase 2A measured results

Drex Max v1.1 got the exact CGv2 relation kind and direction right on **55 of 98 pairs (56.1%)**. It completed all 98 authorized SystemOne requests. The development diagnostic used preselected claim slots, literal source projections and the native adapter. It made no OpenAI inference calls, ran no S2 or P4 operations and excluded the optional mixed-language examples.

The [reference corpus](drex-phase2a.tsv) was reviewed in Codex and committed before the run at `03be954`. All 98 primary labels retained their prior kind and direction. Several interpretation notes were tightened, including the four secondary claim pairings. The frozen references are AI-reviewed development labels. The benchmark used no human adjudication, and it measures classification given the diagnostic projections. Native P1 extraction, P2 retrieval, end-to-end edge admission and production data were outside this evaluation.

- Frozen corpus SHA-256 `fd47d0fed6119db17244c3bf11a5520279b117a388049ea1850aa49c4c3f608e`
- Approval digest `6095ef37138260ee69b14b0d9e0696e9e9925f33faaf80a2c70e6484045df735`
- Native prediction journal SHA-256 `8d55393375eed2f1dc04de2a71ee4152541874b4094afb2a0505f889a1291ea8`
- Local artifacts in `.tmp/cgv2-drex-phase2a-6095ef37` include the frozen plan and corpus, per-request probabilities and usage, spend journal, offline scores and native routing replay.

## Accuracy

| Group | Cases | Kind only | Kind and direction | Correct direction when directional kind matched |
|---|---:|---:|---:|---:|
| Overall | 98 | 63/98 (64.3%) | 55/98 (56.1%) | 17/25 (68.0%) |
| Bulgarian | 48 | 29/48 (60.4%) | 25/48 (52.1%) | 9/13 (69.2%) |
| English | 50 | 34/50 (68.0%) | 30/50 (60.0%) | 8/12 (66.7%) |

Among all 50 directional references, 17 (34.0%) got both kind and direction right. The 43 exact errors comprise 23 positive-kind confusions, 10 false positives on reference negatives, eight direction reversals, one false `no_relation` and one abstention. The false `no_relation` rate on all reference positives is 1/70 (1.4%). On the 19 raw `no_relation` predictions, 18 were correct (94.7%).

## Kind confusion matrix

Rows are frozen references. Columns are Drex predictions. Counts are kind-only, with direction reported separately. `uncertain` is the adapter's abstention outcome.

| Reference ↓ / Predicted → | duplicates | extends | depends_on | contradicts | derived_from | supersedes | supports | no_relation | uncertain |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| duplicates | 10 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| extends | 1 | 6 | 0 | 0 | 3 | 0 | 0 | 0 | 0 |
| depends_on | 0 | 2 | 5 | 0 | 0 | 0 | 1 | 1 | 1 |
| contradicts | 0 | 0 | 0 | 10 | 0 | 0 | 0 | 0 | 0 |
| derived_from | 0 | 3 | 2 | 0 | 1 | 0 | 4 | 0 | 0 |
| supersedes | 0 | 2 | 0 | 0 | 0 | 8 | 0 | 0 | 0 |
| supports | 0 | 5 | 0 | 0 | 0 | 0 | 5 | 0 | 0 |
| no_relation | 2 | 1 | 1 | 6 | 0 | 0 | 0 | 18 | 0 |

| Kind | Precision | Recall | Exact on reference cases |
|---|---:|---:|---:|
| duplicates | 10/13 (76.9%) | 10/10 (100%) | 10/10 |
| extends | 6/19 (31.6%) | 6/10 (60%) | 0/10 |
| depends_on | 5/8 (62.5%) | 5/10 (50%) | 4/10 |
| contradicts | 10/16 (62.5%) | 10/10 (100%) | 10/10 |
| derived_from | 1/4 (25%) | 1/10 (10%) | 0/10 |
| supersedes | 8/8 (100%) | 8/10 (80%) | 8/10 |
| supports | 5/10 (50%) | 5/10 (50%) | 5/10 |
| no_relation | 18/19 (94.7%) | 18/28 (64.3%) | 18/28 |

## Confidence and error analysis

| Provider confidence | Cases | Mean confidence | Exact correct |
|---|---:|---:|---:|
| Below 0.50 | 47 | 28.4% | 16/47 (34.0%) |
| 0.50 to below 0.70 | 10 | 57.6% | 3/10 (30.0%) |
| 0.70 to below 0.80 | 8 | 73.1% | 5/8 (62.5%) |
| 0.80 to below 0.90 | 6 | 83.5% | 4/6 (66.7%) |
| 0.90 and above | 27 | 96.7% | 27/27 (100%) |

The joint-correctness Brier score was 0.1698. The median top-two probability margin was 0.878 on correct decisions and 0.174 on errors. A wide margin still permitted direction reversals. The largest-confidence error, `add-07`, chose base → refinement at confidence 0.8503, top-choice probability 0.8610 and margin 0.8174. The other error above 0.80, Bulgarian `seed-11`, also reversed the specialization. Every correctly named `extends` prediction reversed the direction, including references in both input orientations.

- **Lineage vs corroboration.** Four of ten `derived_from` examples came back as `supports`. Pairs such as the attendance-log inference and the filter-change decision explicitly identify the observation as the origin of a conclusion. Separately, five of ten `supports` pairs were called `extends`, conflating an independently reported test with a detail of the supported proposition.
- **Scope and semantic force.** Six negatives were called `contradicts`. These include tentative Saturday/Sunday alternatives (`seed-47`, confidence 0.785), dry and wet surfaces (`add-52`) and a report of a rumor paired with an observation (`add-55`). The literal projections preserve these cues in the text but supply generic polarity, modality and scope metadata. The run cannot isolate prompt errors from projection effects.
- **Necessary versus sufficient conditions.** The sole false `no_relation` was explicit bonded-storage necessity in `add-13`, with confidence 0.135. The green-button example, `add-43`, was labeled a dependency at confidence 0.153 even though it offers a second opening mechanism.
- **Reference interpretation.** The Bulgarian `seed-05` duplicate assumes both statements refer to the same discussion. Drex agreed under that reading. `seed-53` admits a conversational “some but not all” reading, but literal quantification was frozen beforehand. The reported mismatch retains that reference. Explicit direction reversals, scope conflicts and named lineage errors do not hinge on that pragmatic choice.

## Offline routing replay

The existing native gates were replayed on the same literal projections. These are descriptive counterfactuals from the benchmark. The runtime currently has no qualifying Drex receipt and the replay's actual policy has zero S1 bypasses. The table removes only the missing calibration gate for test candidates above each illustrative raw-confidence cutoff. It retains risk, prerequisite and ambiguity holds and applies the native negative audit probabilities. A positive S2 bypass would still go to P4.

| Raw confidence cutoff | Above cutoff | Gate-eligible before audit | Observed eligible errors | Expected S2 skips after audit |
|---|---:|---:|---:|---:|
| 0.80 | 33 | 18 | 2 | 15.75/98 (16.1%) |
| 0.85 | 29 | 14 | 1 | 12.50/98 (12.8%) |
| 0.90 | 27 | 12 | 0 | 11.00/98 (11.2%) |
| 0.95 | 21 | 11 | 0 | 10.25/98 (10.5%) |

At 0.90 the 12 eligible pairs were nine `duplicates` and three `no_relation`. After negative audits, expected S2 escalation is 87 of 98 pairs (88.8%). This corresponds to at most $0.049566 in avoided S2 reservations at the earlier $0.004506 single-pair ceiling. S2 cost and latency savings were not measured. The same-sample result cannot establish held-out risk, and fully structured P1 inputs can trigger additional holds.

Use narrowly targeted follow-ups. First, test a refinement-direction rewrite with fixed and swapped A/B pairs, and contrast explicit inference lineage with independent empirical support. Then repeat on normal P1 projections for scope, conditions and attribution. If measuring selective routing next, prioritize high-confidence duplicates and audited negatives on new BG and EN data. Retain S2 on `extends`, `derived_from`, close rivals, prerequisite cues and existing high-risk classes. No production receipt or prompt change was made.

## Provider metering

All 98 responses reported the exact model `drex-max-v1.1`. The provider reported 121,203 input and 42,686 unbilled output tokens. At the documented $0.03 per million input tokens, the measured usage amounts to **$0.00363609** before rounding. The standing ledger settled **$0.003685** with per-request micro-USD rounding and zero unsettled reservations. The balance is **$4.724783**. The invoice was unavailable. Median measured request latency was 526 ms. [Drex pricing and request limits](https://console.nace.ai/docs/drex/reference/models)
