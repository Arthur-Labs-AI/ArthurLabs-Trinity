# Drex selective routing calibration

**P6-B is blocked on independently verified development evidence.** The native executor can use a validated Drex receipt. This checkout has no reviewed live receipt, and the paid runner requires one before consuming the package digest.

## Root cause and current evidence

Drex Max v1.1 returns a choice, provider confidence and a full label probability distribution. The native adapter preserves the confidence as a raw score and uses choices within 0.10 of the winner to flag ambiguity, weak separation or rival predicates. It supplies no evidence spans for positive predictions. A floating-point confidence field and a validated output shape do not establish calibration against CGv2's ontology. [Drex response reference](https://console.nace.ai/docs/drex/guides/reading-answers)

Previously the router expected a descriptor-keyed score-to-probability table. P6-B supplied no table, so every valid S1 answer gained `uncalibrated_confidence`. The original implementation required S2 whenever a positive lacked classifier citations. P4 already receives original source material and validates its own citations. The historical conservative router also escalated for risk, dependencies, complex conditions, competing kinds, conflicting values and scope. Its stratified audit sent sampled negatives to S2.

| Available evidence | Calibration status |
|---|---|
| Two real Drex decisions in the historical smoke | Both contradiction proposals escalated and neither was audit eligible. There was no S1 negative to fit or validate. |
| Existing 56-scenario development TSV | Includes seven kinds, directional and linguistic controls and 18 draft-negative pairs. Its independent review is pending. Use it as a starter review queue. |
| Standing development ledger | 43 settled calls, $0.271532 charged, $4.728468 remaining and no outstanding calls. The recorded runs contain S2/P4 calls and supply no reviewed Drex decision cohort. |

The [98-case Drex Phase 2A run](quality/drex-phase2a-results.md) supplies exploratory observations scored against frozen Codex-reviewed labels. It does not meet this production calibration contract. There are zero independently verified observations meeting the contract. Drex kind/direction accuracy, false negatives, selective risk, acceptance, operational audit coverage and realized savings on a disjoint verified cohort are therefore undefined. The two historical smoke decisions demonstrate 2/2 escalation and 0/2 S1-only acceptance on that smoke. The Phase 2A report records subsequent paid usage and a descriptive offline routing replay.

## Protocol and compatibility

`cg2.drex-selective.4` supports the confidence-first native policy. Drex needs a compatible threshold for the predicted class. A valid classification at or above its threshold continues without S2. A positive goes to blinded P4 for an independent reading and citations, followed by native evidence verification. A negative keeps the original Drex decision and audit sampling provenance. Semantic annotations remain available to verification and audit. An explicit abstention, missing calibrated threshold or below-threshold score goes to S2. The separate negative audit reads eligible samples from persisted observations and does not schedule S2.

The [confidence-first routing report](quality/drex-confidence-first.md) records the exploratory 0.80 replay and fresh Drex evaluation. A receipt can qualify one class while leaving other classes on S2.

The receipt binds the exact Drex descriptor, wire construction and validation code, prompt, input/answer schemas, ontology, scorer and native routing code. It also binds the routing policy version, high-risk rules, previous-error scope, audit rates and seed. Financial caps remain bound in the run manifest. Any wire or router code change invalidates the receipt until it is refitted and validated against compatible observations.

P5 graph evolution and P6-B both invoke the native P3 executor and router. A matching receipt can be installed into either caller's native policy through the same validation function. An intentionally different policy needs separate fit and validation. P6-B keeps its diagnostic P4 namespace. This policy does not activate product inference. The independent audit restored the dedicated P2 embedding adapter.

## Production qualification evidence

The separate [Phase 2A accuracy diagnostic](quality/drex-phase2a.md) uses 98 primary pairs and issues no receipt. The production fitter still requires separate fit and validation data. The two supported language groups and the existing per-group evidence floors carry forward to version 4. Older receipt versions remain ineligible.

Use exact native observations from Drex Max v1.1 after P1 on an independent development corpus. Freeze the two corpora, labels and family membership before examining validation predictions. Use two independent reviewers and a separate adjudication record. Keep the primary gold kind and direction, exact source evidence and pragmatic qualifiers in the review record. Include semantic ambiguity as a distinct class. Use representative reviewed negatives as well as difficult positive or ambiguous cases that Drex might falsely dismiss. A sample containing only known true negatives cannot validate selective risk.

Both splits must cover all seven kinds, both directional orientations, true negatives, ambiguity, necessary and sufficient conditions, evidence and refinement, and Bulgarian and English cases. Mixed-language examples belong only in optional exploratory robustness reports. Use one case per independent family in the statistical analysis. The import rejects repeated source bodies, family IDs, case IDs and review digests across splits. The reviewers and custodian establish provenance and family independence. The runner can check their attested hashes and structural coverage.

For each predicted class, the fitter selects the lowest observed confidence threshold with at least 16 eligible fit decisions and zero fit errors. Negative validation requires 80 eligible decisions at that fixed threshold in each language, with zero errors in each group. This yields a simultaneous one-sided exact 95% upper risk bound below 5% over the two negative strata. Positive validation requires 118 eligible decisions per language for each admitted kind, also with zero errors. The bound covers up to 14 positive kind and language strata. A positive with the wrong kind or direction fails the predicted class. The minimum counts apply in addition to the positive and ambiguous coverage controls. The statistical statements apply to the reviewed development distribution and depend on independent families.

At current published/recorded caps, each avoided single-pair Luna S2 reservation saves at most $0.004506. The replay reports the full-enrollment universal-S2 and adaptive reservation totals at the same cap and the difference. Drex and the other stages are held fixed in this comparison. No savings have been established on a real independently reviewed cohort. The standing $1 per-run and $5 cumulative ledger limits apply separately to any authorized development collection, with one outstanding request and zero retries. An available ledger balance is separate from approval of the specific corpus and data exposure.

## Offline execution

The replay consumes reviewed exports, performs no model calls and expects the following JSON.

- The root contains `schema_version: "cg2.drex-reviewed-development.1"`, `split` (`fit` or `validation`), `descriptor` and `operation` (the Drex key and operation hash printed by P6-B prepare), `reviewers` (two distinct IDs), `adjudication` (record ID), `review_sha256` (digest of the adjudicated review record) and `rows`.
- Each row contains `id`, `family`, `language` (`english` or `bulgarian`), `tags`, `reference` (the native `Label` JSON or explicit null for genuine ambiguity), and `observation` (the native P3 `Observation` with uncalibrated S1, or a documented missing S1 reply). Required coverage tags are `necessary_prerequisite`, `sufficient_trigger`, `evidence`, `refinement` and `reverse_direction`.
- Export actual decisions and source revisions from development runs. Keep the annotated labels in the offline replay and reviewer custody. The installed receipt contains hashes, validation counts and threshold only.

```sh
python3 -B tools/p6b_runner.py calibrate \
  --fit "$REVIEWED_FIT" --output "$FIT_REPORT_DIRECTORY"

python3 -B tools/p6b_runner.py calibrate \
  --fit "$REVIEWED_FIT" --fit-report "$FIT_REPORT_DIRECTORY/calibration-report.json" \
  --validation "$REVIEWED_VALIDATION" --output "$VALIDATION_REPORT_DIRECTORY"
```

Freeze the first report before opening validation. The second command verifies equality with the exact previously frozen report before reading the validation cohort. For a different native routing policy, use the same uncalibrated `--policy` JSON in both invocations. The output includes kind/outcome accuracy, direction accuracy with both denominators, `no_relation` false negatives, error strata, the fit risk–coverage curve and the single frozen validation operating point. It reports counts and Wilson intervals for descriptive rates, the exact gate for zero-error language strata, and routing, audit and cost figures when qualified. A blocked run writes its report without generating a receipt.

Only pass the independently approved `calibration.json` to `prepare --calibration`. The frozen benchmark records its bytes and effective policy, and the runner verifies both before dispatch. The private P6-B benchmark is outside calibration and remains unopened.
