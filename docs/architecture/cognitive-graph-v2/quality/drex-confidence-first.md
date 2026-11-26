# CGv2 confidence-first routing

## Routing policy

`cg2.drex.confidence-first.1` applies to native Drex Max v1.1 using `drex.systemone.examples.2`. The diagnostic caller keeps a distinct proof namespace under its own versioned policy ID. Receipt version `cg2.drex-selective.4` binds the exact operation and policy. Earlier receipts cannot qualify this route.

```mermaid
flowchart LR
    D[Drex System One] --> O{Conservative}
    D --> N{Confidence-first}
    O -->|Uncertain, held or sampled negative| S[Luna System Two]
    O -->|Accepted positive| P[Blinded Luna P4]
    O -->|Accepted unsampled negative| C[Record negative]
    N -->|Uncertain or below qualified threshold| S
    N -->|Accepted positive| P
    N -->|Accepted negative| C
    C -.->|Confidence-first audit sample| A[Separate review queue]
    S -->|Positive proposal| P
    S -->|Negative with required native checks| C
    P --> V[Native evidence verification]
    V -->|Verified| G[Publish graph edge]
```

Source validity, permissions, claim identity, revisions and accounting still gate execution. Scope, qualifiers, prerequisites and related signals remain available in the structured input and for verification. Explicit uncertainty and unusable responses can use S2 recovery under the existing execution guards. No receipt is installed. During qualification, 0.80 is a fixed exploratory operating point. Unqualified predictions remain on the S2 path.

## Old and new replay at 0.80

A skip is a candidate-level S2 invocation avoided relative to escalating every candidate. The conservative estimates account for its expected in-lane audit draw. The confidence-first column counts normal routing only. Receipt differences, provider availability, batching and S2/P4 outcomes can change real request counts and cost. New audit samples represent review work of their own.

| Cohort | Raw exact kind and direction | Conservative escalation | Confidence-first escalation | Positive skips, old → new | Negative skips, old → new | BG old → new skips | EN old → new skips |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Development, displayed claims | 90/98 | 60.5% | 36.7% | 31 → 50 | 7.75 → 12 | 16.5 → 29 / 48 | 22.25 → 33 / 50 |
| Structured native P1 form | 31/32 | 89.1% | 37.5% | 3 → 19 | 0.5 → 1 | 1.5 → 8 / 16 | 2 → 12 / 16 |
| Disjoint native seed development | 13/14 | 100% | 42.9% | 0 → 3 | 0 → 5 | 0 → 0 / 1 | 0 → 8 / 13 |
| Fresh near-miss and positive probes | 24/24 | 66.7% | 45.8% | 3 → 5 | 5 → 8 | 4 → 7 / 12 | 4 → 6 / 12 |

Every acceptance in either policy replay at 0.80 matched the frozen reference. The reduction in escalation is 23.7, 51.6, 57.1 and 20.8 percentage points respectively, calculated from unrounded counts. For example, development skips rise from 38.75/98 to 62/98. The structured set uses frozen native P1-shaped claims with qualifier and source context fields. Its literal renderings and swapped presentations reuse the same 32 families and are excluded from the table. Cohorts are reported individually. The seed cases share project context and the development cases influenced prompt selection.

### Accepted by reference kind at 0.80

Cells show conservative → confidence-first accepts out of the number of reference cases. Conservative fractional counts reflect audit sampling. All accepted cases were exact.

| Reference | Development | Structured | Native seed | Fresh |
| --- | ---: | ---: | ---: | ---: |
| contradicts | 0 → 10 / 10 | 0 → 4 / 4 | 0 → 0 / 1 | 0 → 1 / 1 |
| depends_on | 0 → 0 / 10 | 0 → 0 / 4 | 0 → 0 / 1 | 0 → 0 / 1 |
| derived_from | 7 → 7 / 10 | 0 → 2 / 4 | — | 0 → 0 / 1 |
| duplicates | 10 → 10 / 10 | 1 → 3 / 4 | 0 → 1 / 1 | 1 → 1 / 1 |
| extends | 10 → 10 / 10 | 2 → 4 / 4 | 0 → 1 / 1 | 1 → 1 / 1 |
| supersedes | 0 → 9 / 10 | 0 → 4 / 4 | 0 → 1 / 1 | 0 → 1 / 1 |
| supports | 4 → 4 / 10 | 0 → 2 / 4 | — | 1 → 1 / 2 |
| no_relation | 7.75 → 12 / 28 | 0.5 → 1 / 4 | 0 → 5 / 9 | 5 → 8 / 16 |

## Confidence sweep

Cells show wrong / accepted under reported confidence. The exploratory scores have no probability calibration guarantee.

| Threshold | Development (98) | Structured (32) | Native seed (14) | Fresh (24) |
| ---: | ---: | ---: | ---: | ---: |
| 0.60 | 2/80 | 0/25 | 0/11 | 0/22 |
| 0.70 | 1/72 | 0/23 | 0/9 | 0/16 |
| 0.75 | 0/68 | 0/22 | 0/9 | 0/14 |
| 0.80 | 0/62 | 0/20 | 0/8 | 0/13 |
| 0.85 | 0/57 | 0/16 | 0/6 | 0/12 |
| 0.90 | 0/52 | 0/14 | 0/6 | 0/10 |
| 0.95 | 0/42 | 0/12 | 0/6 | 0/8 |

At 0.80 the probability of the returned choice accepted 62, 21, 8 and 13 respectively. The gap between the top two probabilities accepted 58, 17, 6 and 12. All were exact. On development, at comparable coverage reported confidence at 0.80, selected-choice probability at 0.80 and margin at 0.75 each accepted 62 exact decisions. At 0.60 the selected probability accepted 82 with three errors and the margin accepted 72 with zero. These scores are on different scales. Reported confidence remains the simplest measure to qualify with the current receipt format. The data do not establish a repeatable advantage for a replacement score or an empirical transform.

The highest-confidence miss in the replay was a Bulgarian `supports` → `extends` error at 0.711. Development also mislabeled a distinct Bulgarian scope as a contradiction at 0.672. The structured projection and its endpoint swap both missed the same Bulgarian evidence-versus-refinement case, at 0.435 and 0.335. An archived literal rendering from the same families mislabeled an implicit dependency as `no_relation` at 0.414. Its structured counterpart was correct. None of these errors clears 0.80. Evidence versus refinement, implicit prerequisites, and scope or attribution that can create spurious conflicts remain useful qualification probes. No high-confidence direction errors were observed in the four tabled cohorts.

## Fresh live run

The [frozen reference](drex-confidence-first-fresh.tsv) contains 12 Bulgarian and 12 English authored claim pairs, covering eight positive and 16 near-miss negative decisions. The labels were authored with Codex before dispatch and have no independent human adjudication. These probes use displayed claims. The earlier 32-case replay supplies the structured source-context evidence.

Drex returned all 24 predictions through the native adapter. BG and EN each scored 12/12 exact. The confusion matrix is diagonal. Its counts for `duplicates`, `extends`, `depends_on`, `contradicts`, `derived_from`, `supersedes`, `supports`, and `no_relation` are 1, 1, 1, 1, 1, 1, 2 and 16. There were zero wrong directions and zero false negatives among eight positive cases. At 0.80, eight negatives cleared the threshold, four per language. The challenge mix was chosen to probe near misses and yields neither a representative false-negative rate nor a production risk bound.

The run reserved a ceiling of $0.188760. Drex reported 47,176 input and 10,544 output tokens. The standing ledger settled $0.001428 at the configured model rates, including per-request rounding. Provider invoice reconciliation was unavailable. The ledger ended at 561 settled requests, $0.297391 used, $4.702609 remaining and zero outstanding. The run made zero Luna calls. It did not measure P4 quality, graph publication or dollar savings from S2 skips live. [Drex model rates](https://console.nace.ai/docs/drex/reference/models)

Frozen reference SHA-256 `e6066149fe8692baffb9c7d2771e7a18923c58237964ac53a95cb73e709b36ca`. Native request plan SHA-256 `a9ccca6fbcbfcb357cd270a76939fa1ffb0dbe8639eecf3edce2ef61f9aeaec6`. Raw prediction journal SHA-256 `08636bb18bfc38cb9aeaa8fd265a396271f6c9a621e71dd634baa91b328c8515`.

## Negative audit and qualification

The diagnostic policy deterministically samples 5% of accepted negatives using the run ID, ordered candidate identity and policy seed. The stored route records sampling probability and the draw. The separate native read path exposes selected, current negatives for independent review and respects existing source and permission checks. This change supplies the audit selection and read path. A future review consumer needs to record reviewed outcomes and investigate recovered positives before reporting miss rates. Sampled negatives still close in the normal path and the audit never dispatches S2 itself.

The Rust architecture is ready to enter production qualification. Bypass remains disabled for unqualified classes. Production qualification needs a frozen fit/validation split of independent native input families, with exact scoring by BG and EN. Include overlooked positives and ambiguous cases among likely accepted negatives, and verify blinded P4 acceptance and rejection on the routed positives. The fresh 8/8 accepted negatives and five accepted positives are useful diagnostic evidence. They are below the existing production evidence floors. No exploratory threshold or receipt was promoted.

## Regression results

The full Rust library run finished with 1,441 passed, five failed, and 48 ignored. The five failures reproduced on starting commit `470faed`: four pairing-QR tests and one native security registry assertion. The graph filter within the completed run had 135 passes, zero failures and 18 ignores. The six Python collector and accounting tests passed.

The 18 graph ignores cover the Drex Phase 2A entry point, seven separately gated live evaluations, the private qualification entry point, six archived replays requiring saved artifacts, two dry plans, and one standing-ledger initializer. The authorized Drex entry point was exercised separately for planning, collection and replay. Offline graph tests cover the calibrated positive path through blinded P4 and native proof, negative audit separation, low confidence and abstention, fail-closed accounting, permission and revision fences, and persistence. Live P4 performance on the confidence-first accepted subset remains unmeasured.
