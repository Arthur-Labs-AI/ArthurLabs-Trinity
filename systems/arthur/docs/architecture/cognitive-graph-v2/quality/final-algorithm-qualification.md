# CGv2 algorithm qualification before UI

**Disposition:** Keep `drex.systemone.examples.2` as the native System One default. The current evidence does not qualify a production S2 bypass or the live end-to-end graph for UI integration. No prompt, ontology, calibration threshold or product activation changed in this qualification.

## Live Drex on native claim structures

All 64 new requests used the native adapter and exact optimized descriptor. The inputs retained original source bodies and used native Rust validation for projection identity and exact spans. The cohorts and input files were frozen before dispatch. The 0.80 replay threshold came from the previous campaign and was carried forward unchanged. The private P6-B holdout was outside this work.

| Cohort | Exact kind and direction | BG | EN | Direction given correct directional kind | False `no_relation` on reference positives |
|---|---:|---:|---:|---:|---:|
| Native seed train fixtures | 6/10 | 2/4 | 4/6 | 3/3 | 0/6 |
| Disjoint native seed development fixtures | 13/14 | 1/1 | 12/13 | 3/3 | 0/5 |
| Structured projections of the 32 prior validation pairs | 31/32 | 15/16 | 16/16 | 19/19 | 0/28 |
| Structured endpoint-swap check | 7/8 | 2/3 | 5/5 | 4/4 | 0/7 |

The train and development fixtures are the public repository's authored native projections from separate project families. The 32-pair comparison reuses the prior campaign's validation sentences and labels, isolates the change from literal to structured input, and is not another independent set. Its exact score increased from 29/32 to 31/32. This format comparison used hand-authored projection metadata, including scoped conditions, quoted context, negation and attribution. It includes both official languages, all seven relations and hard negatives. Every kind scored 4/4 except `supports`, at 3/4. All eight predictions were consistent under endpoint swap, including the one consistently wrong `supports → extends` prediction. The prior four archived P6-A native projections retain their measured 3/4 result with exact wire hashes and descriptor rechecked offline. They are Bulgarian and contain saved or fixture projections. They do not establish accuracy on fresh Luna P1 outputs.

Important residual behavior:

- The structured Bulgarian evidence case `fresh-28` still became `extends` in both orientations. The exact original test context was present. A qualifier hold and low confidence prevented hypothetical bypass. No production proof was attempted.
- On `train-package-initial-p1`, Drex proposed a duplicate instead of a dependency. The native complex-conditions hold applied. Three other train errors were positive proposals on negatives, including the reported-speech fixture. The holds sent all four to S2 in the counterfactual replay.
- The disjoint English negative `dev-contrast-initial-p1` was called a contradiction at confidence 0.545. Both complex-conditions and high-consequence holds applied. The structured attribution case `fresh-29`, missed in the previous literal run, was correctly classified in both orientations.
- No reference positive was predicted `no_relation` in this small run. This does not establish a production false-negative rate. Previous literal-input and archived results remain separate evidence. All seven errors across the four current arms, including the repeated swap error, were below 0.55 confidence and had native holds.

## Selective routing

The replay uses the actual optimized descriptor and the existing native router. It hypothetically removes only the uncalibrated-confidence hold for predictions at or above the cutoff, then applies the configured negative audit probability. P4 remains mandatory for every positive. Eligible decisions are observations for further qualification. They do not install a receipt.

| Input | Correct/eligible at 0.80 before audit | Eligible kinds | Expected S2 skips after negative audit |
|---|---:|---|---:|
| Native seed train | 1/1 | One duplicate | 1/10 (10.0%) |
| Disjoint native seed development | 0/0 | — | 0/14 |
| Structured 32-pair format check | 4/4 | Two refinements, one duplicate, one negative | 3.5/32 (10.9%) |
| Structured endpoint swaps | 0/0 | — | 0/8 |

The structured format check projects 28.5/32 S2 escalations (89.1%) after audit. Only two refinements clear the 0.90 cutoff. Source and condition holds make the prior literal-input estimate of 14/32 skips unrepresentative here. The small set contains too few eligible decisions for the existing per-kind, two-language production receipt and includes too little independent negative evidence. Keep S2 routing in force. Focus any future sample collection on simple, high-confidence duplicates and refinements, plus audit-eligible negatives with near-miss positive controls. The current evidence supports continued evaluation of the chosen descriptor under those gates.

## Complete pipeline and lifecycle tests

The evolving-graph test now starts with unpublished objects and runs the fixture extractor through the P1 writer. It checks both current claim publications and all four object and claim vectors before asserting the first graph. The same native worker then traverses retrieval, S1, S2, P4 writer and SQLite lifecycle with injected fixture providers. The outcome matched a fresh rebuild at all four checkpoints, including source correction, stale edge invalidation, history supersession and one correctly directed extension. There were zero missed new edges and zero stale active edges. Incremental execution used four S1 and four S2 requests, versus ten classifier requests for rebuilds. The fixture charged zero provider dollars and accumulated 11 synthetic micro-USD of semantic accounting.

| Stage | Offline evidence | Live-provider evidence for current configuration |
|---|---|---|
| P1 and P2 | Extraction publication, UTF-8 grounding, fallback, index identity and dimensions, restart and staleness. Fused retrieval recovered 5/5 positive claim candidates at rank ≤5 on the native development fixture, using 17 synthetic embedding requests. | New 64-call Drex diagnostic used existing native structures and authored projections. Fresh Luna extraction and live embedding recall were outside authorization for this run. |
| P3 | Seed benchmark escalated 26/26 intentionally audited candidates, recovering 12 scripted S1 false negatives. The synthetic direct-positive and negative-audit paths also passed. | Drex-only classifier performance is measured above. No actual S2 calls were made. |
| P4 and SQLite | Label-aware P4 script verified all 12 reference positives and rejected all 14 deliberately overproposed negatives. Directions matched 8/8 directional positives. All 18 graph checkpoints matched, with zero false Verified or missed edges. Synthetic wire tests exercise blinded Luna reading and proof, grounded writes, unresolved proof holds and diagnostic isolation. | Fresh Luna S2/P4 semantic quality, realized escalation, acceptance and rejection across the production chain, and live total inference cost remain unmeasured. |
| Revisions | Four-step integrated timeline plus restart, corrupt index repair, revision fences, membership moves, permissions, policy changes and human decision persistence. | No live end-to-end provider run through revision evolution. |

Rust compilation, **134 focused native tests** and **six offline Python fixture tests** passed. These figures establish deterministic behavior under the test contracts. Fixture answers deliberately include references and cannot establish model quality.

## Release blockers and cost

1. **Production same-model P4 admission and wiring.** The current trusted policy rejects an S2 and P4 sharing the same model identity. Same-model Luna verification currently runs under the isolated diagnostic policy, which cannot grant Trusted UI eligibility. The product CGv2 scheduler and cloud-capable P5 composition are also absent. The fixture-only worker retains its cloud gate. A future product policy needs a separately qualified blinded Luna operation and an explicit production composition.
2. **Live pipeline evidence.** A bounded, authorized BG/EN pass on actual Luna P1 projections through the dedicated embeddings, Drex, optional S2 and blinded P4 remains required. It must measure retrieval recall, verified kind/direction, missed edges, audit and escalation behavior, revision correctness and total cost. No new OpenAI call or estimate was treated as an observed full-pipeline result.
3. **Selective production routing.** No class met the existing receipt criteria here. The observed direction strength supports keeping the optimized classifier as the S1 default, with existing holds and S2 routing. The safe bypass rate remains unqualified.

The 64 Drex calls reported **106,673 input and 28,171 output tokens**. At the published rate, usage was **$0.00320019** before rounding. The standing ledger settled **$0.003229**, with zero outstanding reservations and **$4.704037** remaining. Invoice totals were unavailable. New paid OpenAI spend was zero. [Drex pricing](https://console.nace.ai/docs/drex/reference/models)

The run journals, frozen inputs, route replays, checksums and offline logs are under `.tmp/cgv2-final-qualification`. The earlier qualification and optimization artifacts were preserved. Native qualification test changes are in `5a6b9c2`.
