# Arthur Studio — full Muse live execution, 23 November 2026

## Executed outcome and verdict

**The authorized full 40-idea real-provider workload was executed through the ordinary macOS application and inspected after restart.** All 40 current sources have valid complete Muse extractions: **111 claims and 151 real OpenAI vectors**. Native discovery selected **796 unique claim pairs**, involving **284 distinct idea pairs**. All selected candidates reached a terminal request state: **333 Drex calls, 796 Muse S2 calls, and 58 Muse P4 HTTP calls for 31 positive candidates**. P1 used 40 main calls plus one separately metered diagnostic. Embedding used 40 HTTP requests. Total inference requests: **1,268**.

The resulting graph has **30 diagnostic Suggested proposals**, of which **4 retain native reason `grounded`**, **17 `ambiguous_primary`** and **9 `semantic_interpretation_mismatch`**. One additional relation is **Deferred / `invalid_citation`**. There are **zero Verified/Trusted relations**. The Suggested count is not a count of independently accepted semantic facts.

**Verdict: CONDITIONAL GO for this supervised, diagnostic live-provider workflow; NO-GO for reliable autonomous semantic graph acceptance.** The pipeline can execute the full corpus and persist its results, but extraction required one explicit native operator recovery, candidate coverage remains bounded, two semantic decisions remain unresolved, and 26 of 30 proposals are ambiguous or disputed. No precision or recall claim is made without an independently reviewed reference set.

There is no queued or in-flight eligible work, no outstanding envelope and no new unknown-usage hold. All 40 current worker jobs are terminal `partial`, reflecting bounded coverage and unresolved/review outcomes. The app truthfully reports incomplete analysis and refuses to retry the same exhausted revisions. This is not an exhaustive-discovery or all-semantic-decisions-resolved claim.

## Project, build and actual authorization

The requested old Live Ready project `c91bdaf6-3b9c-4881-89bd-a0587e3b3f3a` already contained the prior Luna experiment. It was preserved. A fresh project was created through the existing native authentic-corpus preparation path:

- **CGv2 Playground — Muse Live (40 ideas)**
- Project: `6e434e5e-8c40-4d3b-90f3-7661ee12f677`
- Ordinary application profile: `dev.kaloyan.arthur.arthurlabs`
- 40 original ideas, 21 English / 19 Bulgarian, eight topics, original captures and fresh identities; no seeded model answers.

The application bundle is `apps/arthur/src-tauri/target/debug/bundle/macos/Arthur Studio ArthurLabs.app`, bundle ID `dev.kaloyan.arthur.arthurlabs`, built without `cg2-ui-fixture`. Analysis used binary SHA-256 `00cc78099215edfd153e1cf7e7c65445afb459e2f0774f6495584425a824146c`. The final rebuilt/restarted binary from code commit **`05d991c`** has SHA-256 **`6dac381b19a1ff19a6219a7958f84971e259374a758248acd79ed51053bede6b`**. Final inspected process: PID 93699.

The actual GUI journey selected this project, inspected all 40 ideas, verified the locked embedding identity, and saved cloud consent through Graph setup. Connect All displayed the real Muse Contributor/Meta training, OpenAI embedding and Drex disclosure, explicitly stating no total monetary ceiling. The actual Run button started the worker at approximately **13:11:51 UTC / 15:11:51 Sofia**. The first queue finished around 14:21 UTC; the recovered source finished by **14:25:13 UTC / 16:25:13 Sofia**. Final rebuilt-app/restart/no-eligible-work checks completed afterward.

Accessibility automation used `tools/arthur_gui_ax.swift`, System Events and ordinary window screenshots, reusing the established ScreenCaptureKit workaround. No consent event was fabricated, and no fixture-only app supplied answers.

## Exact providers and integration changes

| Stage | Provider/model | Versioned operation |
| --- | --- | --- |
| P1 | OpenCode Go / `muse-spark-1.3-contributor` | `cg2.extraction.unique-quotes.muse.3` |
| P2 | OpenAI / `text-embedding-3-small`, 1536 dimensions | Existing locked project embedding identity |
| P3 | Drex / `drex-max-v1.1` | `drex.systemone.examples.2` |
| S2 | OpenCode Go / `muse-spark-1.3-contributor` | `cg2.semantic.scr.muse.1` |
| P4 | OpenCode Go / `muse-spark-1.3-contributor` | `cg2.verification.scr.muse-diagnostic.1` |

Authenticated model metadata confirmed strict structured output, the Responses endpoint and the requested reasoning mode. Actual Muse requests used `https://opencode.ai/inference/go/openai/v1/responses`, an application user agent and a stable session header. Exact returned model identity was validated on every response. Unsupported OpenAI-only request fields are removed by the existing Muse adapter; there was no silent Luna fallback. See [official OpenCode Go documentation](https://opencode.ai/docs/console/go/). Metadata and usage snapshots are included with the evidence.

The smallest application composition change adds version-1 `graph-diagnostic-config.json`, keyed by exact project identity. Only this project selects `language_provider: opencode` and `unlimited: true`. Other projects keep their previous provider and bounded defaults. General chat settings, historical Luna records, ontology, thresholds, confidence-first routing and ranking are unchanged. No unqualified direct S1 bypass was enabled.

No owner-imposed cumulative monetary cap is applied to this project. Durable reservations, unique dispatch markers, unknown-usage accounting, finite attempts, cancellation, provider errors and bounded operation guards remain active. A protected append-only project audit records each Muse dispatch and returned model/usage/Go allowance. HTTP 400/schema incompatibility is distinguished from rejected credentials, and Go quota/rate errors have appropriate GUI labels. Source citations still pass the unchanged native parser. Muse P1 now receives the same qualifier-containment and non-overlapping exact-quote instructions already used by the corrected Luna adapter, with a distinct version.

P4 remains a separate blinded operation/context. Same-model S2/P4 is not independently qualified Trusted verification; native publication remains diagnostic Suggested or Deferred.

## Extraction and recovery

All 40 main Muse P1 HTTP requests returned completed responses. Thirty-nine passed native extraction validation, producing 108 claims. **Restart during provider response** initially failed `InvalidCitation`. Its failed attempt and duplicate-dispatch history were preserved. This was a citation-contract/model-output failure, not authentication, transport, model substitution or unsupported JSON schema.

One separately metered genuine Muse diagnostic used the same immutable source and unchanged request contract. It produced three claims and passed the normal native parser. The actual unedited structured response, model identity, tokens and source snapshot are in `p1-citation-diagnosis.json`; it was never replaced by fabricated claims.

After the first queue had fully drained, the app was quit normally. A one-use native operator helper verified the audited completed Muse request, exact project/revision/title/body, existing failed extractor and absence of running jobs, reparsed the genuine response and saved it through `save_graph_claims` and normal journal/storage validation. It did not infer again, revise the source or erase failed history. The ordinary app was relaunched; actual Connect All, disclosure and Run completed that source's real embedding, retrieval, Drex and S2 work. The 39 valid extractions were reused.

This is **40 complete current extractions, not 40 first-pass successes or an automatic recovery claim**. The temporary live diagnostic/publication helpers were removed after use; their exact source is archived in `operator-recovery-source.txt`. The operator-recovery test passed and confirmed three genuine claims, preserved attempts and zero inference dispatch during publication.

Final extraction: **59 claims from 21 English ideas; 52 from 19 Bulgarian ideas**. Thirteen ideas have two claims, 23 have three and four have four. Mean 2.775 claims per idea. Current extraction failures: zero; historical main-run P1 citation failures: one.

## Retrieval and coverage

All 40 source ideas participated in native discovery. Real OpenAI embedding produced **40 object + 111 claim vectors**, each 1536-dimensional. Forty embedding HTTP requests reported 8,585 input tokens; conservative native preflight estimated 37,322. There were no unmetered embedding requests or failed current vectors.

Forty native semantic runs persist **796 unique selected claim-pair candidates / 796 observations**, involving **284 distinct idea pairs** out of 780 possible unordered pairs. This is selected-candidate coverage, not recall. Ranked multichannel discovery, channel quotas, per-object diversity and candidate bounds were preserved; no all-pairs P3 expansion was forced. The historical audit does not persist the complete discarded ranked/channel-hit set, so no invented total for all preselection hits is reported.

All 40 plans record `partial_budget` / `candidate_coverage_bounded`, meaning bounded candidate selection rather than an exhausted monetary authorization. Thirty-nine original plans retain `partial_claims` and one missing vector from the then-failed source. The recovered source's final plan has `partial_claims: false` and zero missing vectors. All **current** 151 vectors exist. Historical plans were not erased or presented as having been recomputed against the repaired corpus.

Read-only posthoc checks, with no expected answers supplied to inference:

- **Offline demo baseline / Студен старт на демонстрацията:** one claim pair was retrieved. Drex called it `contradicts`; Muse S2 changed it to directional `depends_on`; P4 retained `ambiguous_primary`. This is a semantic adjudication concern, not a retrieval omission.
- **Old default review path / Нов маршрут за преглед:** no selected claim pair, despite the newer source explicitly cancelling the old route. This is an identifiable bounded-retrieval omission in this execution.
- **Restart during provider response / Тест на възстановяването след прекъсване:** no selected claim pair even after the genuine P1 recovery. This is another relevant posthoc retrieval gap.
- **Memory entries with provenance / Памет без валиден източник:** no selected claim pair. They share a provenance theme, but thematic similarity alone does not prove one of the seven relation kinds.

Full observed decisions and source statements for these cases are in `posthoc-cases.json`. No classifier optimization, verifier weakening or new relationship answers were inserted.

## Drex System One

**333 real HTTP calls classified 796 selected claim pairs.** All finished with reported model `drex-max-v1.1` and reported token accounting; no uncertain/in-flight request remains.

| S1 result | Claim pairs |
| --- | ---: |
| no_relation | 784 |
| supports | 7 |
| duplicates | 3 |
| extends | 1 |
| contradicts | 1 |
| uncertain / abstain | 0 |

Positive directions: four a-to-b, four b-to-a, four symmetric. Self-reported confidence: min 0.247466, mean 0.944069, max 0.998649. Distribution: 17 below .5, 36 in [.5,.8), 149 in [.8,.95), 594 at least .95. These are uncalibrated values, not measured accuracy.

## Muse System Two

**796 real S2 HTTP calls** returned exact Muse identity. All escalations record `uncalibrated_confidence` under the existing diagnostic policy. No direct S1 bypass or Luna substitution was used.

S2 returned **764 no_relation, 31 positive relations and one abstention**. Positives: 20 supports, six extends, three depends_on, one derived_from and one duplicates. It preserved five S1 positives exactly, changed five to different positive labels/directions, rejected two S1 positives as no_relation, and promoted 21 S1 negatives to positives. Of the remaining S1 negatives, 762 stayed no_relation and one abstained.

Native effective outcomes: **763 no_relation, 31 positive, two unresolved**. The unresolved cases are one S2 abstention and one negative held by the frozen prerequisite/dependency-review rule. Their HTTP requests are finished; these are unresolved semantic decisions, not lost or active network work. Detailed transitions and confidence counts are in `stage-metrics.json`.

## Muse P4 and final graph

The 31 positive candidates triggered **31 blinded reading calls and 27 follow-up assessment/proof calls**, **58 actual P4 HTTP requests**. All returned HTTP success with exact Muse identity. Native outcomes: four grounded, 17 ambiguous-primary proposals, nine semantic-interpretation disagreements, one invalid-citation failure. Thirty assessments persisted; the invalid result remained Deferred. No relation was promoted to independently qualified Verified/Trusted, and no current relation has native status Rejected.

The discarded invalid P4 structured output was not retained by the running audit, which records usage/model/status. The exact `invalid_citation` stage result and its accounting are preserved, but the offending raw slot/field cannot be reconstructed from that record. The native gate was retained; no speculative parser relaxation or blind paid replay was introduced.

| Relation kind | Suggested | Grounded subset | Deferred |
| --- | ---: | ---: | ---: |
| supports | 20 | 4 | 0 |
| extends | 6 | 0 | 0 |
| depends_on | 3 | 0 | 0 |
| duplicates | 1 | 0 | 0 |
| derived_from | 0 | 0 | 1 |
| contradicts | 0 | 0 | 0 |
| supersedes | 0 | 0 | 0 |
| Total | **30** | **4** | **1** |

Eighteen ideas have current Suggested links; 22 are isolated in that projection. 13 unique idea pairs have Suggested proposals; multiple claim-level proposals between the same ideas are not counted as independent idea-pair discoveries. Suggested directions are 16 a-to-b, 13 b-to-a and one symmetric. There are zero stale current relation bindings. All **99 Suggested source quotations** match their source UTF-8 spans exactly; including the stored proposed evidence for the Deferred item gives 105 exact quotations. Valid stored source quotations do not imply that the discarded P4 response was valid or that disputed semantics were accepted.

Examples inspected in the actual app include the cross-language experiment/template support proposal and the source-isolation test supporting the rule that cached search results do not preserve revoked/moved-source permission. The inspector shows source and target revision IDs, direction, exact Muse classifier/verifier identity and the supported-but-diagnostic explanation. A disputed `extends` proposal also shows the explicit P4-disagreement explanation.

## Real request usage and accounting

| Provider/stage | Inference HTTP requests | Reported input tokens | Reported output tokens | Application tariff accounting, USD |
| --- | ---: | ---: | ---: | ---: |
| OpenCode / main P1 | 40 | 35,001 | 65,135 | 0.016546 |
| OpenCode / separate P1 diagnostic | 1 | 865 | 1,812 | 0.000449 |
| OpenAI / embeddings | 40 | 8,585 | 0 | 0.000189 |
| Drex / S1 | 333 | 1,650,522 | 354,325 | 0.049688 |
| OpenCode / S2 | 796 | 1,387,120 | 314,326 | 0.201939 |
| OpenCode / P4 | 58 | 86,987 | 47,382 | 0.018198 |
| **Total** | **1,268** | **3,169,080** | **782,980** | **0.287009** |

Provider totals: **895 OpenCode, 333 Drex, 40 OpenAI inference requests**. Metadata/model/usage GET checks, including the real embedding-model setup check, are separate non-inference reads and are not included in this table. The entire non-inference HTTP count was not durably audited; saved before/mid/after usage and authenticated model metadata are supplied.

Muse's reported totals include **872,514 cache-read tokens and 311,583 reasoning output tokens**. Reasoning is a subset of output, not added to it. Exact per-stage values are in `final-native-checks.json`. Native prices use input $0.10/million and output $0.20/million for Muse, conservatively without cache-read discounts; source metadata reports cache-read $0.002/million. Application step accounting rounds per actual HTTP request; logical combined P4 accounting rounds differently by $0.000008. The table reconciles to the actual step ledger.

OpenCode reports **0.15122156 total allowance/list cost**, with `billing_source: go` and API cash `cost: 0` on all 895 responses. This consumes a finite paid subscription allowance. It is not free/unlimited usage, and neither the configured-rate ledger nor the allowance figure is represented as a provider invoice. Final Go account meters were `ok`: rolling 13%, weekly 5%, monthly 45% (before: 4%, 1%, 44%). Whole-number account meters may include other account activity.

| Ledger item | USD |
| --- | ---: |
| Historical reported usage before this experiment | 0.426530 |
| New reported usage at configured tariffs | **0.287009** |
| Final cumulative reported usage | **0.713539** |
| Historical unresolved usage, preserved | 0.201957 |
| New unresolved usage | **0** |
| Outstanding envelopes | **0** |

Reservations were durable and active throughout. An active $0.12 envelope was not counted as actual spend. No cumulative owner monetary stop truncated the experiment, and no old hold was cleared or relabeled as free.

## SQLite, restart, GUI acceptance and limitations

SQLite `quick_check`: **ok**. Foreign-key violations: **zero**. All 40 current source IDs, titles, bodies and revisions match the saved identity snapshot; text also matches the authentic checked-in corpus. Original ArthurLabs remains 40 ideas / 9 complete extractions / 26 claims / 31 failed. Retest remains 40 / 7 / 19 / 33. The historical Luna Live Ready project remains 40 ideas / 110 claims / 21 Suggested / 5 Deferred. No unrelated project was rewritten.

After all paid work was terminal, the app was quit normally, rebuilt and restarted. Connections Map/List retained **40 ideas, 30 links**. Suggested filtering retained the proposals; Verified filtering was empty. Exact evidence, relation direction, supported and disputed inspector messages were observed. Connect All with no eligible work returned the native no-retry message without a new disclosure or provider dispatch. The project generation audit SHA-256 and ledger totals were unchanged after restart and this GUI check. The app is left on this Muse project's Connections List with supported source evidence open.

The Home screen still uses the intentionally legacy-only shared relation index and showed zero connections while Connections correctly showed the 30 CGv2 proposals. Home/idea counter projection parity remains a UI limitation; this experiment did not change that broader projection design. The map also renders claim-level multiplicity densely. These are not evidence that native CGv2 storage lost its relations.

The remaining limitations are bounded, partially historical discovery coverage; omitted relevant pairs; uncalibrated S1 escalation; same-model S2/P4; one manual genuine-response extraction recovery; one retained P4 citation refusal; two unresolved semantic decisions; and 26 ambiguous/disputed proposals. These prevent an unqualified autonomous semantic-quality GO. No precision/recall claim, classifier optimization, trust promotion, ontology rewrite or CGv2.5 work was performed.

## Tests, local commits and evidence

- **161 native tests passed, zero failed, 18 opt-in tests ignored**, using the `graph_` filter, including the full offline 40-source lifecycle/restart test. These regression fixtures are separate from the real inference results above.
- **658 frontend tests across 50 files passed**, followed by TypeScript and production frontend build. One intermediate run began before the new credential-error translation was written and failed its translation-completeness check; the final complete run passed.
- The ordinary macOS bundle built successfully. Existing repository compiler warnings and the earlier unrelated full-suite macOS/schema baseline failures are not represented as fixed or as a fully green whole-repository suite.
- Implementation commit: **`05d991c`**. The final report is a separate local documentation commit. No push, merge or release was performed.

Evidence archive: `arthur-muse-live.zip`, containing selected screenshots, stage metrics, real generation audit, source identities, actual diagnostic response/operator-helper provenance, posthoc cases, native integrity/restart checks and test/build summaries. It excludes credentials and the full application databases.

Key screenshots: `01-40-ideas.png`; `02-muse-unlimited-disclosure.png`; `03-real-muse-processing.png`; `04-live-supported-evidence.png`; `05-live-source-citations.png`; `06-persisted-map.png`; `07-persisted-supported-evidence.png`; `09-persisted-disagreement.png`; `10-final-restarted-list.png`. Accessibility snapshots also record the empty Verified filter and final native no-retry state.

## Claims per original idea

| # | Language | Original source title | Current claims |
| --- | --- | --- | ---: |
| 1 | en | Run ledger ownership | 2 |
| 2 | bg | Един отговорник за изпълнението | 3 |
| 3 | en | Handing a run to another worker | 3 |
| 4 | bg | Граница за паралелните работници | 2 |
| 5 | en | Queue starvation in the night build | 3 |
| 6 | en | Memory entries with provenance | 3 |
| 7 | bg | Памет без валиден източник | 2 |
| 8 | en | Graph edges as navigation | 4 |
| 9 | bg | Кога да пазим стара връзка | 3 |
| 10 | bg | Локален индекс на техническите решения | 4 |
| 11 | en | Offline demo baseline | 4 |
| 12 | bg | Студен старт на демонстрацията | 2 |
| 13 | en | Offline queue with idempotent replay | 3 |
| 14 | bg | Локален модел за кратки обобщения | 3 |
| 15 | en | Laptop pilot observations | 3 |
| 16 | en | Cloud escalation consent | 3 |
| 17 | bg | Граница на съгласието при облачна заявка | 3 |
| 18 | en | Old default review path | 3 |
| 19 | bg | Нов маршрут за преглед | 3 |
| 20 | bg | Резерв при прекъсната заявка | 2 |
| 21 | en | Source boundaries for agent tools | 2 |
| 22 | bg | Смяна на достъпа по време на работа | 2 |
| 23 | en | Redacted traces for team support | 3 |
| 24 | bg | Локално пазене на учебни примери | 3 |
| 25 | en | Isolation test with a moved source | 3 |
| 26 | en | Proof requirement for changing build rules | 2 |
| 27 | bg | Резултат от повторяемите проверки | 3 |
| 28 | en | Choosing the first verification template | 3 |
| 29 | bg | Време за възстановяване на контекста | 2 |
| 30 | en | Editor shortcuts for recurring reviews | 3 |
| 31 | en | Read-only reviewer role | 3 |
| 32 | bg | Отказ при незавършено предаване | 2 |
| 33 | en | Restart during provider response | 3 |
| 34 | bg | Тест на възстановяването след прекъсване | 3 |
| 35 | bg | Среща на екипа във вторник | 4 |
| 36 | en | Localized onboarding reminders | 2 |
| 37 | bg | Избор на етикет за настройките | 3 |
| 38 | en | User-facing service notice | 2 |
| 39 | bg | Поддръжка на растенията в офиса | 3 |
| 40 | en | Quiet hours for release notifications | 2 |
