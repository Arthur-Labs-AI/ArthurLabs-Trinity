# P6-A independent claim adjudication experiment

**P6-B remains NO-GO for trusted model-generated relations.** The candidate is an offline experiment. The reviewed reference and untouched holdout requirement has not been met.

## Diagnosis from preserved evidence

The experiment uses the SHA-256-pinned bounded SCR journal (`b2e3168bdfc9244a6d5ebadb23320e1cbde128734051fac43159213d82cc4787`). That journal records the complete selected P1 projections, native decisions, neutral P4 readings and proof bundles. Earlier SCR and v6 journals provide comparisons. The existing journals, databases and benchmark split are preserved.

| Case | Source and baseline evidence | Assignment to stage |
|---|---|---|
| 17 | The selected assertion prohibits acceptance without the certificate. P1 preserved the whole sentence and left its condition list empty. The archived Drex hypothesis was a dependency. In the latest run S2 returned `distinct`; the dependency review gate Deferred the case without P4. | Condition interpretation and relation selection. The paired S2 reading does not reveal whether it saw and mishandled the clause or missed it. P4 did not adjudicate. |
| 26 | The originating measurement is A. B gives the derived decision and carries the measurement in a separate context slot. The first SCR attempt omitted that slot and never reached proof. The bounded run recovered B→A, cited the context on both stage readings and kept the edge Suggested. | Earlier source-context omission. Latest relation kind and endpoint compilation were correct. The combined proof flag cannot resolve whether applicability, explicit context review or an additional rival caused the final hold. |
| 41 | A reports an empirical observation under a dry-floor condition. B asserts the measured outcome under the tested scope. Both stages selected a refinement B→A. Native compilation followed the roles they supplied. | Source proposition identity and relation selection. The journals contain no isolated claim judgments that would separate the two further. The refinement failed to qualify. |
| Bulgarian–English support | Bulgarian A reports testing; English B states the possible behavior of the same pump. P4 chose an inference B→A. The earlier SCR journal also shows an incompatible pair of role labels for a purported refinement. | Empirical-evidence versus inferred-conclusion interpretation and relation selection. Native comparison held the disagreement. |
| English overlap | The benchmark expects unresolved ambiguity. The bounded run selected a refinement but held it during proof. No human adjudication of the competing interpretations is available here. | An ambiguity control. The held state agrees with the reference; the legacy proof flag cannot show whether the model recognized the intended ambiguity. |

The latest saved proof used the expected rival codes for 26. It does not show whether the model explicitly reviewed B's context. The existing diagnostic patch records applicability, reviewed context completeness and additional rivals individually for future calls.

## Candidate contract

One strict request contains one selected P1 claim, its revision, its source and numbered assertion/context slots. It contains no counterpart interpretation, pair label or preferred direction. The reply has typed claim form, polarity, modality and attribution, plus exact excerpts for subject, predicate, commitment, conditions, quantifiers, time, applicability scope and premise context. Every excerpt binds to a slot and resolves without normalization to a unique UTF-8 range on the immutable revision. The original text and P1 projection remain authoritative.

Two separately validated responses are required for the comparison. Their publication bindings prevent a result from being reused on a different claim or revision. Comparison receives the source profiles and compiles its frame through existing native ontology roles. Governed actions, necessary conditions, sufficient triggers, observations and inferred conclusions have distinct representations. The prototype holds a candidate when known qualifiers go missing, when attribution makes factual contradiction unsafe, when endpoint interpretations conflict, or when the existing native veto applies.

A compatible comparison is a discovery candidate. A future live run should collect a fresh P3 hypothesis separately. P4's comparison and proof may use its own source interpretations and frame. Keeping P3 out of both P4 payloads preserves independence. A positive fixture still goes through the existing native proof contract. Missing conditions, incompatible scope, unresolved rivals or failed native grounding cannot yield Verified. This offline prototype has no paid entrypoint, relation writer, or new claim store.

## Offline evidence and live gate

Four saved source pairs and fresh Bulgarian, English and mixed-language near misses exercise source identity, slot grounding, necessary-versus-sufficient conditions, refinement versus support, native inference direction and preservation of an actual unresolved proof. Their expected interpretations were authored for development. They are not independently adjudicated labels and are ineligible as qualification holdout examples.

The independent reviewer should receive fresh synthetic source pairs before seeing candidate output. They should annotate each claim separately, citing exact assertion/context slots for each expected dimension. After freezing those annotations, they should annotate relation kind, native endpoint roles, applicability, distinguishing evidence, plausible rivals and expected disposition, including acceptable ambiguity. The custodian should hold back the labels, pin both source and label digests, and reveal labels only once the candidate revision and predictions are recorded. Any case seen during tuning becomes development data.

The proposed comparison reuses the preserved baseline observations and paid costs. Candidate discovery recall is measured on adjudicated positive pairs regardless of proof disposition. Verified precision is measured separately on persisted Verified decisions, and is undefined when there are no Verified decisions. Per-case records should identify claim interpretation, relation selection, role compilation, applicability, context review, rival handling and disposition individually.

At approved verifier rates, four P4 requests per case at 12,288 maximum counted input tokens and 2,048 enforced output tokens cost at most $0.163840 per case. A separate P3 hypothesis at its existing caps adds at most $0.036864. A four-case plan has a $0.802816 configured-rate upper bound and fits a proposed $0.85 run ceiling. An independently reviewed holdout requires its own frozen case count and admission check before dispatch. These are planning bounds. The existing durable ledger must reserve the exact counted input and enforced response bound for each request, with one active request and zero automatic retries.

No paid requests were made for this iteration. The prototype and replay do not determine whether the candidate improves live accuracy or positive recovery.

## Offline stage runner and reviewer handoff

The scripted runner now executes Claim A, Claim B, comparison and proof in order. It retains each validated reading even if a later stage fails. An invalid individual response stops before pair comparison. A negative or unresolved comparison stops before proof. Proof retains independent applicability, reviewed-context completeness, typed rival findings and the native admission result. Tests exercise all paths without a network transport. The native assessor's outcome in this runner is a test result. It does not persist an edge or count toward qualification.

The reviewer can use `qualification/holdouts/p6b-v1/` as a destination convention outside the implementation worktree. That path is currently unpopulated for this experiment. The reviewer should hold the actual source cases, expected interpretations, evidence references, disagreement resolutions and signed-off approval record. Only the following public JSON fields are accepted by the offline handoff parser.

| Field | Format |
|---|---|
| `schema_version` | `arthur.p6b.holdout.1` |
| `sha256` | Lowercase 64-character SHA-256 of the immutable package bytes |
| `case_count` | Total across all language groups |
| `language_distribution` | Positive integer counts for `bulgarian`, `english` and `mixed` |
| `qualification_criteria` | Frozen, nonempty criteria declared by the reviewer |

A well-formed manifest does not establish independent review or authorize dispatch. The reviewer should cover every relation kind, negative controls, necessary and sufficient conditions, empirical support, inference direction and contextual ambiguity. Keep the sealed cases and annotations out of the implementation session until candidate freeze. Bind the frozen commit, model and schema identities, and criteria to the public digest before release. A future runner must verify the package digest at use, consume that digest once across candidate revisions, and preserve failed and inconclusive results. The reviewed holdout's size and exact request bounds determine whether the current token caps can fit the $1 run limit.

The paid comparison stays NO-GO until the independently approved sealed package is supplied and the frozen candidate can run inside the enforced budget. No substitute holdout was created.
