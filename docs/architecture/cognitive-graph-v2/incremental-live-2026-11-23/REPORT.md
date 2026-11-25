# CGv2 — completed incremental live validation, 23 November 2026

The real Connect All execution completed in Arthur Studio. The resulting graph is open in **Arthur Studio Remediation**, project **CGv2 Playground — Muse Live (40 ideas)**. This application uses the isolated profile `dev.kaloyan.arthur.remediation-review-final`; the original ArthurLabs database and provider audit file retain their starting SHA-256 hashes.

**Verdict: ready for a supervised diagnostic demonstration; not yet ready for dependable diagnostic recommendations or a general semantic-quality sign-off.** Discovery recovered all six previously omitted reference relationships, but P4 still has false acceptance and ambiguity problems at claim level. Suggested and even diagnostic `grounded` are not Trusted/Verified. Zero relationships were promoted to Trusted. No push, merge or release was performed.

## Execution and preservation

- Implementation baseline: remediation `340dc7a`, evidence `f121fae`, plus completed-assessment reuse guard `5fd8a81`. The guard reuses a completed current, permission-valid assessment under its original evidence policy; explicit re-verification remains available separately. It prevents this discovery refresh from repeating historical paid P4 calls or rewriting historical edges. Its regression test passed, including stale-source and worker-fence rejection.
- Real providers: Drex `drex-max-v1.1`, descriptor `drex.systemone.examples.2`; OpenCode Go `muse-spark-1.3-contributor` for S2 and blinded P4. All 571 additional Muse responses identify that exact model. No fixture provider supplied live answers.
- Discovery version `cg2.discovery.2`. The offline ranking-only estimate was 455 new pairs. A provider-free replay against a disposable backup of authoritative native state found **462**, including existing incident-edge expansion. Actual execution processed all 462 and another **31** admitted as new graph edges became available: **493** unique new pairs, no preflight pair missing. The historical/new decision sets are disjoint. Both S1 and S2 covered exactly 493 unique new candidates, each once; see `incremental-integrity.json`.
- All **40 ideas, 111 existing claims and 151 real embedding vectors** are preserved. Additional P1/extraction and embedding requests: **0**. All 796 historical observations and their requests, verification attempts, relationships and history remain byte-identical as rows in the isolated result. The broad preservation comparison also checked the other copied projects.
- The live audit runs from **19:50:13 to 20:44:26 Europe/Sofia**, 23 November 2026. All 40 discovery deltas were consumed; no source generation remains queued; no worker/request is in flight. A second provider-free native refresh on a disposable copy of the final database enqueued zero deltas and found no worker leases (`native-postflight.json`). This checks the current versioned frontier, not an unrestricted re-ranking of every possible pair. The native UI correctly reports incomplete analysis: all 40 sources have bounded candidate coverage, and some outcomes require review. This is queue completion, not an exhaustive all-pairs or all-positive semantic success claim. After restart the UI says no work can be retried for these revisions.
- Existing quotas, permission gates, idempotency and accounting remain active. Native classification runs retain max 64 requests, max 1,000,000 tokens, max 100,000 microUSD, and max retries 0. No project dollar ceiling was imposed. No error outcome was overwritten or selectively retried to improve the graph.
- New P4 assessments use `cg2.evidence.10.muse-diagnostic.1` and descriptor `cg2.verification.scr.muse-diagnostic.2`. Historical evidence keeps its original policy. Same-model diagnostic qualification continues to cap publication at Suggested.

## Required comparison

| Measure | Original | Incremental addition | Result |
|---|---:|---:|---:|
| Unique observed claim pairs | 796 | 493 | 1,289 |
| Real Drex S1 requests | 333 | 211 | 544 |
| Real Muse S2 requests | 796 | 493 | 1,289 |
| Real blinded Muse P4 HTTP requests | 58 | 78 | 136 |
| Positive effective classifications | 31 | 45 | 76 |
| Native diagnostic grounded proposals | 4 | 9 | 13 |
| Ambiguous primary proposals | 17 | 17 | 34 |
| Semantic interpretation disagreements | 9 | 15 | 24 |
| Deferred proposals | 1 | 4 | 5 |
| Visible Suggested links | 30 | 41 | 71 |
| Connected idea pairs (any Suggested reason) | 13 | 9 | 22 |
| Ideas with a Suggested connection | 18 | 9 | 27 |
| Isolated ideas | 22 | −9 | 13 |
| Trusted/Verified relationships | 0 | 0 | 0 |

The 493 new outcomes comprise 445 no-relation decisions, 45 positives and 3 unresolved S2 invalid-citation results. The 45 positive classifications led to 45 native P4 attempts: 41 assessed proposals, three invalid-citation Deferred proposals and one truncated Deferred proposal. P4 made 78 HTTP requests because proof follows only a positive independent reading; not every attempt requires two calls. Total additional inference requests: **782**. No historical classification or assessment was reissued.

Canonical claim-pair duplication: **0**. Several list labels repeat the same idea titles because they represent distinct claim pairs; these are not duplicated historical edges. All historical edge payloads remain unchanged. All **238 stored relation evidence spans** match exact UTF-8 source substrings; **0** stale revision bindings. Deferred citation failures contain no fabricated accepted evidence.

## Reference relationships

Reference labels come from the existing single-assistant source review, not a human-adjudicated gold benchmark. Relationship directions below are normalized to corpus claim labels rather than native canonical A/B ordering. Every one of the 14 has a retained or new real observation; this does not mean all 14 passed verification.

| Case | Reference claim pair | Final classification | Native disposition |
|---|---|---|---|
| R01 | 1.1 / 2.2 | 2.2 extends 1.1 | suggested / semantic_interpretation_mismatch |
| R02 | 16.3 / 17.1 | 16.3 duplicates 17.1 | suggested / grounded |
| R03 | 15.1 / 14.1 | 15.1 supports 14.1 | suggested / grounded |
| R04 | 15.2 / 14.2 | 15.2 supports 14.2 | suggested / ambiguous_primary |
| R05 | 25.1 / 21.1 | 25.1 supports 21.1 | suggested / semantic_interpretation_mismatch |
| R06 | 25.1 / 21.2 | 25.1 supports 21.2 | suggested / grounded |
| R07 | 25.1 / 22.2 | 25.1 extends 22.2 | suggested / semantic_interpretation_mismatch |
| R08 | 27.1 / 26.1 | 27.1 supports 26.1 | suggested / grounded |
| R09 | 27.2 / 26.1 | 27.2 supports 26.1 | suggested / semantic_interpretation_mismatch |
| R10 | 27.3 / 26.1 | 27.3 supports 26.1 | suggested / semantic_interpretation_mismatch |
| R11 | 28.1 / 27.1 | 28.1 derived_from 27.1 | deferred / invalid_citation |
| R12 | 27.1 / 28.2 | 27.1 extends 28.2 | suggested / ambiguous_primary |
| R13 | 34.2 / 33.3 | 34.2 supports 33.3 | suggested / semantic_interpretation_mismatch |
| R14 | 19.1 / 18.1 | 19.1 supersedes 18.1 | suggested / ambiguous_primary |

R02, R03, R04, R07, R13 and R14 are the six newly recovered cases. R02 and R03 became native grounded diagnostic suggestions. R04 and R14 remain ambiguous; R07 and R13 disagree with the blinded reading. Historical R11 remains Deferred/invalid citation and was not silently retried under a different policy. Overall: four reference cases grounded, nine disputed/ambiguous Suggested, one Deferred.

## Negative controls

- **R27 (35.1 / 39.1):** correctly rejected: no relation.
- **R28 (36.1 / 40.1):** correctly rejected: no relation.
- **R29 (23.2 / 24.1):** unselected; no decision.
- **R30 (8.4 / 26.1):** positive classification; suggested / semantic_interpretation_mismatch.
- **R31 (25.2 / 21.1):** positive classification; suggested / semantic_interpretation_mismatch.
- **R32 (9.2 / 7.1):** positive classification; suggested / ambiguous_primary.
- **R33 (19.3 / 17.1):** positive classification; suggested / ambiguous_primary.
- **R34 (26.2 / 5.1):** positive classification; suggested / semantic_interpretation_mismatch.

Correctly rejected controls: **2/8 overall** (R27, R28); **1 newly processed control**, R27, correctly rejected. R30–R34 are five historical false-positive classifications preserved unchanged; P4 held all five ambiguous/disputed and none is grounded. R29 was not selected, so it cannot be counted as a correct rejection. There is no new grounded negative-control failure, but the historical false positives remain visible in the Suggested graph. Do not report negative-control precision as 8/8.

## New P4 failures and semantic quality findings

The run retained and investigated every new failure without lowering checks:

- **Three P4 invalid-citation failures**, at independent-reading decoding: candidate `3c2d8245476ba11b9c1bc2237b85f278849705297fadac344ff908126d10e803` selected B assertion 1 when that side has only assertion 0. Candidates `a9da115929ebc2b644b92fd338a43bb00441fe01bbea272df6acc331c3b5cbd2` and `d7e3945812d457c4a827cabea9b76dbb5d7deef6d9e35c63def203ce8e20d235` logged primary indexes 0/0 yet failed the native citation-bound check. That check also covers additional-assertion indexes and context bounds; the current safe audit does not retain all selector arrays or the full response. Their precise offending sub-selector cannot be reconstructed from this evidence. The report preserves response lengths/hashes and all logged selectors; it does not invent a raw-wire explanation. All three remain Deferred.
- **One P4 truncation:** reading request `d0a709cd3390a4495815f04dc3c0a8846254a41189a141389b20a78953dd0e68-reading` returned provider status `incomplete`, consuming the 2,048 output-token bound. It remains Deferred/truncated. Finite output/retry limits were not raised.
- **Three S2 invalid-citation outcomes** are separately unresolved classification outcomes, not accepted positives or P4 failures.
- **Seventeen ambiguous and fifteen disagreement results** have persisted source readings, proof findings and model provenance where available. For example, R07 was proposed as `extends`, while independent evidence review rejected that interpretation. These are review results, not transport failures.

The nine native grounded additions also require semantic caution. Manual inspection found questionable accepted contradictions: `492888265367…` compares *queue a capture offline* with *do not open a saved project before an online check*, which are different actions; `7d9813975e64…` and `5829d38792a8…` treat the bare scope sentence *This baseline applies to the default demo profile on the company laptop* as contradicting an opening prohibition. That scope sentence alone does not assert the opposite opening commitment. Accepted supersession proposals `981955dbd614…` and `a88ca3dd1333…` bind explanatory historical observations rather than the actual old routing rule. These are concrete claim-level precision concerns despite native proof fields passing. The safer routing supersession `7f50d3ba79ce…` binds the new local-first rule to the actual old cloud-first rule. The restart evidence, local pilot support and consent-equivalence additions provide useful demonstration cases.

**Native grounded count is an execution result, not a claim that all nine are semantically correct.** No relationships were relabeled, deleted, promoted or reverified to hide these findings. A dependable diagnostic-quality sign-off needs resolution of claim-versus-context scope leakage, proof overacceptance, and the remaining citation diagnostics; Trusted qualification additionally requires its separate independent model/human policy.

## New connected idea pairs

- Тест на възстановяването след прекъсване ↔ Restart during provider response.
- Резерв при прекъсната заявка ↔ Restart during provider response.
- Локален индекс на техническите решения ↔ Laptop pilot observations.
- Memory entries with provenance ↔ Кога да пазим стара връзка.
- Локален модел за кратки обобщения ↔ Laptop pilot observations.
- Смяна на достъпа по време на работа ↔ Source boundaries for agent tools.
- Смяна на достъпа по време на работа ↔ Isolation test with a moved source.
- Old default review path ↔ Нов маршрут за преглед.
- Cloud escalation consent ↔ Граница на съгласието при облачна заявка.

These include disputed suggestions; connectivity is not a grounded-only quality measure.

## Remaining isolated ideas

- Граница за паралелните работници.
- Offline queue with idempotent replay.
- Redacted traces for team support.
- Локално пазене на учебни примери.
- Време за възстановяване на контекста.
- Editor shortcuts for recurring reviews.
- Read-only reviewer role.
- Среща на екипа във вторник.
- Localized onboarding reminders.
- Избор на етикет за настройките.
- User-facing service notice.
- Поддръжка на растенията в офиса.
- Quiet hours for release notifications.

## Actual additional usage and cost

| Provider/stage | Requests | Input tokens | Output tokens | Native configured-rate accounting |
|---|---:|---:|---:|---:|
| Drex S1 | 211 | 1,018,855 | 219,379 | USD 0.030677 |
| Muse S2 | 493 | 856,021 | 208,057 | USD 0.127439 |
| Muse blinded P4 | 78 | 115,498 | 66,119 | USD 0.024810 |
| Total | 782 | 1,990,374 | 493,555 | **USD 0.182926** |

The Drex and S2 token accounting records are provider-reported (`estimated=false`). The native amount prices actual reported tokens at configured rates with per-request rounding; it is not a payment receipt. OpenCode response usage reports cash `cost=0` against Go subscription allowance: **0.07957893 S2 + 0.02067802 P4 = 0.10025695** allowance units consumed. This is finite subscription usage, not a claim of unlimited free inference. Drex invoice/balance settlement is not exposed by the saved native responses; its USD 0.030677 is configured-rate accounting, not independently confirmed invoice cost.

Durable total reported accounting moved **USD 0.713539 → 0.896465**. Historical unresolved usage **USD 0.201957** is unchanged. Additional unresolved reservation amount: **0**. Outstanding analysis reservations after completion: **0**. No new unknown provider attempt was left unresolved.

## Real macOS GUI acceptance

The real Tauri application was exercised with Connect All → Run graph analysis. After completion both Connections Map and List showed **40 ideas / 71 links**. The evidence inspector showed Suggested · Diagnostic, exact bilingual source quotations, classifier/verifier identities and source/target revision IDs. A disputed proposal exposed its independent-reading disagreement and failed evidence checks. The original app was left unchanged.

The isolated app was terminated and relaunched. macOS initially restored a 150×136 window; restoring its size and position exposed the normal interface. Native screen capture then worked. After restart the graph and all stored relation payloads matched, the list and citations remained accessible, and semantic/P4 request counts plus the full provider audit hash remained unchanged through the restart and subsequent idle inspection (over two minutes). No Connect All call was made after completion. The snapshots are actual UI captures, not reconstructed mockups.

- [Restarted Connections map](gui-restarted-map.png)
- [Restarted list and diagnostic provenance](gui-restarted-citations.png)
- [Exact bilingual citations after restart](gui-restarted-source-evidence.png)
- [Verification explanation from real UI](gui-verification-explanation.ax.txt)
- [Restart and original-preservation checks](restart-validation.json)

The Home page still displays the legacy 0-connections summary; Connections is the authoritative CGv2 view. Similar title-level rows in the list represent distinct claims and can be confusing during a demonstration.

## Delivered graph and evidence

Open the existing **Arthur Studio Remediation** application at:
`apps/arthur/src-tauri/target/debug/bundle/macos/Arthur Studio Remediation.app`

Its resulting native data is in:
`~/Library/Application Support/dev.kaloyan.arthur.remediation-review-final/arthur.db`

The project remains `6e434e5e-8c40-4d3b-90f3-7661ee12f677`. No project/source rename was used to invalidate historical bindings. The active app contains the actual persistent graph. [graph.json](graph.json) additionally exports all 40 sources and all 76 native relationship records, including Deferred outcomes and exact evidence. It contains no credentials. [new-pair-decisions.csv](new-pair-decisions.csv) enumerates all 493 new pairs and stage outcomes. [additional-audit.json](additional-audit.json), [usage.json](usage.json), [reference-dispositions.json](reference-dispositions.json), [evaluation.json](evaluation.json) and [native-preflight.json](native-preflight.json) contain the supporting execution evidence.
