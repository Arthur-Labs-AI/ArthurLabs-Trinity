# Arthur Studio — live GUI acceptance, 2026-11-22–23

## Final outcome

Final GUI/storage verification: **23 November 2026**. The owner explicitly authorized real provider testing after the controlled GUI journey. The two-source live smoke passed. The 40-source worker exhausted its eligible queue and persisted 21 diagnostic Suggested proposals, but **reliable semantic graph acceptance remains NO-GO**: all 21 proposals retain disagreement/ambiguity, five P4 results failed citation validation, and two S2 attempts remain uncertain. The app truthfully ends partial; this is not an all-candidates-completed or semantic-quality success claim.

The actual final ordinary app is open on Connections → List in the real 40-source project, showing **40 ideas, 21 links** and the explicit P4-disagreement explanation. There are zero queued/running worker jobs, zero queued/in-flight requests, and zero outstanding monetary envelopes. The two uncertain historical-in-this-run requests are preserved, not silently replayed.

All 40 authentic source revisions are unchanged. All have valid complete extractions: 16 retained from `cg2.extraction.unique-quotes.luna.1`, and 24 recovered with `cg2.extraction.unique-quotes.luna.2`. They contain 110 claims and 150 indexed vectors (40 object + 110 claim vectors).

The active ordinary profile is `dev.kaloyan.arthur.arthurlabs`, project `c91bdaf6-3b9c-4881-89bd-a0587e3b3f3a`, “CGv2 Playground — GUI Acceptance (Live Ready)”. The controlled fixture profile and the two historical ArthurLabs projects remain intact.

## Confirmed live defects and fixes

1. **P1 wire instructions omitted native containment rules.** The initial live run produced 16 valid extractions and 24 `InvalidCitation` failures. A separate, explicitly metered, one-request diagnostic reproduced an exact condition quote outside its claim's anchor/context. The unchanged parser correctly rejected it. The application prompt now explicitly requires qualifier containment, non-overlapping anchors and unambiguous exact quotations. Its adapter identity advances to `.luna.2`; existing valid complete `.luna.1` projections remain byte-for-byte unchanged. Only current old-version failures with a confirmed `InvalidCitation` result qualify for a new source generation. Unknown, truncated and pending attempts are not reopened, and all old attempts/accounting remain recorded. The real GUI rerun recovered all 24 failed sources. Commit `767a53e`.
2. **Successful diagnostic suggestions were displayed as unfinished inference.** The two-source smoke completed all selected inference with no coverage deficit and persisted a Suggested duplicates relation, yet the UI said both sources had incomplete analysis. Native progress now reports a separate count for current consumed jobs whose only remaining requirement is human review. The UI displays “Analysis finished with suggestions awaiting review.” Genuine coverage/failure deficits remain incomplete; worker states, retry limits and trust gates are unchanged. Verified through the rebuilt GUI after restart, without another smoke inference request. Commit `767a53e`.
3. **P4 confused the byte limit with the token limit.** A real deferred candidate's blind-reading request measured 8,268 JSON bytes, or 12,364 with the existing 4,096-byte framing allowance. It was incorrectly tested against the 12,288-token cap instead of its declared 24,576-byte allowance. Admission now uses the descriptor's byte limit; actual input-token preflight remains capped at 12,288 per call, and output, step and total monetary limits are unchanged. The corrected application verifier has transport identity `cg2.verification.scr.luna-diagnostic.2`; the P6-B adapter is unchanged. Commit `f83fadc`. The follow-up recovery in `653d926` queues only current endpoints of an old, finished Budget refusal, excludes pending/uncertain/new-adapter attempts, and reuses cached classification. Its regression verifies no additional S1/S2 call, preserved historical attempts and idempotent queuing.

4. **The inspector hid P4 disagreement.** A live `depends_on` proposal from “Cloud escalation consent” to “Old default review path” remained Suggested with native reason `semantic_interpretation_mismatch`; the blind P4 reading had returned `no_relation` with incompatible scope. The inspector previously displayed only “Suggested · Diagnostic” and the verifier model. It now explains whether P4 supported, disputed, or could not establish one clear relationship. Admission, statuses and algorithm remain unchanged. These are review proposals, not a semantic-quality acceptance. Commit `4978343`; the final GUI restart verified both disagreement and ambiguity explanations. The smoke project also verified the supported-proposal explanation.

Regression fixtures contain only the authentic checked-in playground sources and real structured replies, with no credentials: `live-citation-reproduction.json` and `live-p4-wire-reproduction.json`. The extra diagnostic used the same native durable reservation/settlement ledger, reserved at most $0.12, and recorded $0.000233 at configured rates. It did not mutate source records. The temporary single-use diagnostic harness was removed after capturing the reproduction.

## Live smoke

Project `24d39454-c54f-4145-b6f5-9dacf8c36002`, two synthetic sources with body “The ceramic tile is blue.”

The real GUI Connect All → disclosure → Run graph analysis path dispatched Luna extraction, OpenAI embedding, Drex S1, Luna S2 and blinded Luna P4. Both source projections were complete; one diagnostic Suggested duplicates relationship persisted and survived the rebuild/restart. Its ID is `50ec4adaa52becee3d1340462c465416d63c284559893e25497bfa286abcb151`.

Incremental reported usage was $0.000806 at configured rates, with no new unresolved hold. This is application-priced usage, not a provider invoice. Evidence inspection showed the exact source text, revision identities, symmetric direction, `gpt-6-luna` classifier/verifier and Drex's 99% confidence. No Trusted/Verified edge was created.

## Authorization, models and accounting

The existing profile ceiling remains **$5 cumulative**, including historical usage and conservative holds. The pre-run ledger held $0.093821 reported usage and $0.192945 unresolved historical usage, leaving at most $4.713234 for this continuation. No ceiling was raised and no historical spending record was cleared.

The ordinary build uses actual provider endpoints, without `cg2-ui-fixture`: OpenAI `gpt-6-luna` for P1/S2/P4, `text-embedding-3-small` at 1536 dimensions, and Drex `drex-max-v1.1` / `drex.systemone.examples.2`. General chat remains separately configured for OpenCode Go. Same-model P4 remains diagnostic Suggested; confidence threshold, ontology and routing are unchanged.

The live worker was deliberately cancelled through the GUI for the two reproduced fixes, then resumed through the existing disclosure. Conservative holds and uncertain requests caused by those cancellations were retained; unknown calls were not replayed. The source corpus, original projects and manual controlled-test link were preserved.

## Verification completed so far

- 657 frontend tests across 50 files, TypeScript and production frontend build passed. One intermediate full run hit the existing IdeasScreen original-capture alert timeout; the full unchanged rerun passed, including all graph regressions.
- The native graph run includes the full offline 40-source lifecycle, safe citation recovery, unknown-hold protection and P4 upgrade/cache preservation.
- 86 native graph tests passed after the final native changes (one existing opt-in live test remained ignored); the separate P4 wire regression also passed. The old full-suite macOS/schema baseline failures from the initial audit were not hidden or claimed fixed.
- The separate unknown-legacy-hold regression passed without provider dispatch.
- The real P4 request now passes the byte gate and reaches credential validation in the zero-network regression; its token cap and rates are unchanged.
- The native macOS bundles built and launched successfully. Final current binary SHA-256: `d03922ef61c2e8ffd4dc910a4972ac1e533f5a1750d7ea64ad0e98c699f7f4ef`; code commit `4978343`. It was launched as PID 33151 and inspected through actual native AX controls.

GUI access uses the previously authorized macOS AX/System Events fallback. To avoid Stage Manager thumbnail screenshots, activate/raise the window and capture it in the same terminal invocation, after the activation animation. Earlier thumbnails are not treated as legible visual evidence.

## Final live workload and remaining limits

- **208 native worker attempts** across preparation, the two deliberate fix/rebuild interruptions, automatic continuation and completion of the eligible queue. All 40 current jobs are terminal `partial` at their three-attempt bound; no source remains queued. The eight-step batch boundary did not require new authorization. Extra disclosures were only for deliberate stop/rebuild/resume actions.
- **782 selected semantic observations**: 741 effective no_relation results, 26 effective positive proposals and 15 without an admitted effective result. The latter comprise six citation-validation failures, two unknown attempts, four S2 abstentions and three S1/S2 dependency disagreements held by the frozen routing policy. These are unresolved semantic decisions, not pending dispatched work.
- Main project logical provider requests: **334 finished S1 requests**, **780 finished S2 requests**, **2 uncertain S2 requests**; none queued/in flight. These are native request records, not a raw-HTTP count.
- P4 retains 28 historical attempts: two old-adapter attempts (including the reproduced Budget refusal), then 26 corrected-adapter attempts, of which 21 returned structured assessments and five failed citation validation. The former Budget edge was subsequently processed by the corrected adapter. No current edge has Budget as its reason.
- Current graph: **21 Suggested** (16 `semantic_interpretation_mismatch`, 5 `ambiguous_primary`), **5 Deferred** (`invalid_citation`), **0 Verified/Trusted**. Suggested count includes claim-level proposals and must not be read as 21 independently supported object-level facts.
- All 40 sources retain bounded candidate coverage. Three source checkpoints retain pre-repair incomplete-discovery/missing-vector coverage diagnostics; these do not mean that current extraction or the 150 current vectors are missing. Their earlier plans/history were not erased. The project has not been exhaustively recomputed or qualified as a complete semantic graph.
- SHA-256 comparison confirms all 40 current source bodies, titles, IDs and revision IDs match the pre-repair snapshot. The original 16 complete projections are byte-for-byte unchanged. The original ArthurLabs project still has 40 objects, 9 complete projections/26 claims and 31 failed projections; the separate Retest still has 40 objects, 7 complete projections/19 claims and 33 failures. SQLite quick check: **OK**.

The remaining abstentions, rejected citations and disagreement/ambiguity require semantic-quality work under the frozen algorithm's future scope. This audit did not weaken evidence checks, add an S2 bypass, promote proposals, modify ontology/routing, reset unknown history, run the private P6-B holdout, or increase spending limits.

## Restart and final GUI checks

The completed worker had no active paid work before ordinary Quit. The final bundle was launched, its actual Connections screen showed 21 persisted links, and both new reason explanations were inspected. Verified → List correctly showed “No connections match this filter.” Returning to All restored all 21 proposals.

Clicking Connect All with no eligible work displayed “No work can be retried for these source revisions,” without another disclosure, provider request or ledger change. Switching to the smoke project showed the corrected review-only completion state and supported-proposal explanation; switching back restored the 40-source project. The final running app is left on the 21-link list and a disputed proposal's evidence, with no background inference running.

The earlier controlled journey remains the evidence for source-edit invalidation, manual-link preservation, revision undo, cancellation/resumption and project isolation. The real corpus was deliberately not revised again after its live run.

## Final accounting

| Profile ledger item | USD |
| --- | ---: |
| Reported usage before this authorization | 0.093821 |
| Additional reported usage, including smoke and the one-request diagnostic | **0.332709** |
| Final cumulative reported usage | 0.426530 |
| Historical unresolved holds before this authorization | 0.192945 |
| New unresolved holds for two interrupted S2 requests | 0.009012 |
| Final unresolved holds | 0.201957 |
| Outstanding step/prior envelopes | **0** |
| Remaining inside the original cumulative $5 ceiling | **4.371513** |

These amounts use the application's configured rates and conservative reservation accounting. They are not provider invoices. No historical hold was released or relabeled as free. Restart, final inspection and the no-eligible-work check left the ledger and provider-request counts unchanged.

## Evidence

Legible final screenshots and read-only native evidence are in the accompanying `arthur-live-acceptance.zip`. Native JSON is scoped to this test project; no credentials or full application database are included.

- `12-final-main-project.png`: actual 40-idea/21-link list with explicit P4 disagreement.
- `10-final-ambiguous-evidence.png`: actual ambiguous-primary explanation with source quotations.
- `11-final-smoke-supported-status.png`: successful review-only completion and supported diagnostic proposal.
- `final-native-evidence.json`: source-preservation checks, graph payloads, remaining reasons and SQLite check.
- `progress.jsonl` / `final-summary.json`: native queue/request/accounting snapshots.

The code changes are local commits `767a53e`, `f83fadc`, `653d926` and `4978343`. No push, merge or deployment was performed.
