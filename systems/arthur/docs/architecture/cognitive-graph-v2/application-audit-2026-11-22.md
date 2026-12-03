# Arthur Studio application audit — 2026-11-22

> Follow-up: the actual controlled macOS GUI journey has now been completed. See [GUI acceptance evidence and remaining live authorization](gui-acceptance-2026-11-22.md). The initial audit below remains a historical record.

## Verdict: NO-GO for owner acceptance

The prepared original project cannot currently demonstrate the requested live Connect All journey. Its 40 source generations have been consumed by earlier partial/deferred work, with zero persisted relationships. Historical ambiguous extraction attempts must not be silently replayed. The Mac UI automation service also fails before returning any Arthur window state. No visual or live-provider success is claimed.

This audit implements integration fixes, exercises the actual 40-source corpus with disk SQLite and controlled providers, and builds the macOS application. It does not replace the required GUI and authorized live acceptance test.

## Starting state and persistent data

- Started on clean `codex/cg2-confidence-first`, HEAD `30dd00c`. No user changes were discarded. The supplied `97f4a78` and `4cf2c87` were earlier commits, not HEAD.
- The already-running ArthurLabs executable was at `apps/arthur/src-tauri/target/debug/bundle/macos/Arthur Studio ArthurLabs.app/Contents/MacOS/arthur`, PID 3098, started at the host-reported 16:42:38. A running process at that path is not evidence of GUI verification, nor does replacing the bundle restart that process.
- Read-only inspection of `~/Library/Application Support/dev.kaloyan.arthur.arthurlabs/arthur.db`: schema 17, SQLite quick check OK, no foreign-key violations.
- Original project ID `3d2fe62f-6fec-468b-a051-a9f49fbb2314`: exactly 40 ideas matching every title/body in the checked-in corpus, 40 matching original captures; 21 English and 19 Bulgarian, eight topics with five ideas each.
- The separate existing Retest project ID is `3deb947a-8a86-42e9-903a-db64aeb5609b`, also 40 ideas and 40 captures. It was preserved.
- The original project's current projections include 9 complete Luna extractions (26 claims) and 31 failed extractions. Its current jobs are 9 partial and 31 deferred, with zero queued source generations and zero CGv2 relationships. This is not an untouched playground.
- Retest has a mixture of earlier Luna and Muse projections, 25 dirty source generations, and no CGv2 relationships. Its state was not reset or automatically analyzed.
- Both projects retain the locked OpenAI `text-embedding-3-small`, 1536 dimensions, cosine, `cg2.embedding.1` identity. The database immutability trigger is present. Device cloud consent is already enabled and cached availability is `available`.
- OpenAI, Drex, and OpenCode credential files are present with mode 0600. Secrets were not printed, copied, or modified. Presence and cached metadata do **not** establish valid credentials or live provider readiness.
- General LLM binding was OpenCode Go. CGv2 had consequently departed from the supplied frozen Luna composition before this audit.

## Confirmed issues and fixes

| Severity | Reproduction | Root cause and disposition |
| --- | --- | --- |
| P1 | Select OpenCode Go for general text, then inspect CGv2 processing/start composition. | General LLM binding also selected graph P1/S2/P4. Fixed: application CGv2 uses OpenAI Luna independently of general text. Other provider settings and historical artifacts are preserved. |
| P1 | Use a complete projection from a different extractor in a new graph run. | Evolution checked completeness but ignored extractor identity. Fixed: republish through the configured extractor before classification; native revision and attempt guards remain. |
| P1/P2 | Run fresh multi-source analysis; inspect early discovery coverage. | Only the focus source was indexed before candidate plans froze; missing vectors were retained in plans that could exhaust retries. Fixed: prioritize current unindexed sources, checkpoint successful index preparation, and defer on index failures. Fresh healthy indexing is drained before discovery. |
| P2 | Reopen a queued source whose job has reached its attempt limit while other sources remain dirty. | `claim_evolution` marked that source failed and returned `None`, terminating the session intake. Fixed: continue selecting other queued work within the same transaction. |
| P1/P2 | Return an authentication failure from a configured provider. | OpenAI 401/403 was not a session halt, and Drex/embedding adapters did not share credential rejection with the controller. Fixed: halt subsequent dispatches, preserve accounting holds, and display a specific credential error. No response body is exposed. |
| P2 | Hold a graph refresh in flight, switch projects, then resolve or reject the old request. | `refresh` lacked the scope fence already used by initial loading. Fixed: discard old-project results/errors and clear previous scope notices/errors. |
| P2 | Restart after analysis and read processing state. | Terminal phase existed only in the in-memory controller. Fixed: reconstruct completed, incomplete/paused, or interrupted status from native progress when there is no controller entry. |
| P2 | Inspect spending after a crash with a durable unsettled step hold. | The UI showed reported/unresolved usage but omitted outstanding reservations. Fixed: show unsettled step and historical envelopes separately, including Bulgarian translation. |
| Test infrastructure | Read AI & Voice details as soon as its heading appears, before asynchronous settings finish. | Reproduced the Settings test reading “Reading the AI settings…”. Fixed the assertion to wait for configured-key metadata; no product behavior or assertion coverage was disabled. |

The stored original diagnostics corroborate incomplete discovery and previously blocked extraction. They do not establish which earlier provider failures were billable. The current original project's historical extraction markers are retained; this audit does not invent safe retry eligibility for ambiguous attempts.

## Architecture reviewed

Inspected native startup/profile ownership and command registration in `lib.rs`/runtime; graph IPC and frontend bindings; schema/migrations, projections, embedding freshness and graph persistence; provider credentials and transport; the explicit graph controller and its reservations; source/job clocks, leases, cancellation/recovery; frontend graph scope, polling, filters, evidence/history, and project graph setup; packaging and tests.

The eight-step limit is a yield boundary, not a fresh consent boundary. The existing session loop already continues batches under one explicit spending ceiling, including due retries. This audit retains the $0.12 step envelope, $0.96 batch envelope, and $5 cumulative profile ceiling. It does not expand classifier candidates, retries, ontology, or model permissions.

The frozen application path remains Luna P1 → dedicated OpenAI embeddings/native discovery → Drex Max v1.1 (`drex.systemone.examples.2`) → Luna S2 when required → blinded Luna P4 → Rust validation/SQLite. Routing retains the confidence-first application diagnostic policy and its 0.80 threshold. Same-model diagnostic P4 remains Suggested, never Trusted/Verified.

## Controlled execution evidence

`full_playground_indexes_before_discovery_across_batches_and_restart` uses the actual checked-in 40-source English/Bulgarian corpus, native capture/distillation writes, native project permissions, and a temporary disk SQLite database. It scripts 82 claims and deterministic vectors; provider replies use the frozen application descriptors and diagnostic policy. These are controlled provider doubles, not HTTP or live inference results and not an accuracy benchmark.

The regression drives native `step_evolution` directly for 160 steps, equivalent to twenty eight-step batches. It checks all 40 complete projections and all 40 indexed source objects before any classification dispatch. It exercises native candidate discovery, S1/S2, diagnostic P4, persisted Suggested evidence, cancellation/resumption at a batch boundary, reopening SQLite, no queued replay after completion, source revision invalidation after another restart, and preservation of an unrelated manual connection. Bounded candidate coverage may remain partial and is reported as such; this is not an exhaustive all-pairs claim. The actual GUI/controller session still needs end-to-end acceptance.

Separate command tests verify durable reservations, settlement and unknown usage retention, duplicate hold rejection, more than one batch under one ceiling, and refusal beyond that ceiling. HTTP adapter tests include a loopback 401 response. No paid provider is involved in these tests.

## Automated verification

Final frontend verification (`npm run check --prefix apps/arthur`): **653 passed across 50 files**, followed by successful TypeScript and Vite production builds. The only build notice is the existing large JavaScript chunk warning.

Full native library verification: **1462 passed, 5 failed, 49 ignored**, 177.68 seconds. The final command regression module was rerun against the latest dispatch guards: **6 passed**. The expanded 82-claim full-project regression also passed separately in 116.69 seconds and in the full suite. Baseline results before edits were frontend 652 passed; native 1455 passed, 5 failed, 49 ignored.

Commands: `cargo test --lib --manifest-path apps/arthur/src-tauri/Cargo.toml`; the same command with filter `commands::graph_v2::tests`; and filter `full_playground_indexes_before_discovery -- --nocapture`. No failing test was hidden or disabled.

The five baseline native failures remain visible and unchanged:

1. Four `native_security::pairing_qr::tests` fail because `PublicIdentity::from_sec1` returns `PlatformUnverified` on macOS. Native identity validation intentionally supports the qualified Windows/Android paths. This audit does not weaken that boundary to satisfy test fixtures.
2. `native_security::tests::e19_e22_registry_uses_runtime_owner_and_production_remains_closed` expects enrollment schema 12, while the current database schema is 17. Its other registry/runtime assertions pass before that stale version assertion.

The reported intermittent Ideas inspector failure was not reproduced in the audit runs. A separate asynchronous Settings assertion race was reproduced and corrected. Ignored billable tests and the private P6-B holdout were not run.

## Actual application verification and remaining GUI checks

Three attempts to bind the already-running ArthurLabs app, including by absolute bundle path, failed with macOS ScreenCaptureKit error `-3811` (“Failed to start stream due to audio/video capture failure”). No accessibility tree, screenshot, or usable window state was returned. The user was asked to make the desktop available while offline work continued.

**No GUI actions, screenshots, visually verified graph, or live provider run are claimed.** Source tests that render React and native projection tests are not native application GUI evidence. A rebuilt bundle also is not a tested application restart.

Still required with desktop access: restart the rebuilt application; select the named project; browse all 40 ideas and both languages; inspect Graph setup and credentials; review Connect All disclosure; run/cancel/resume a controlled provider session in a separate fixture profile; inspect Suggested evidence, map/list/filters/history; restart; edit a test source; check stale links and preserved manual links; restart again. Preserve the original profile's historical attempts.

## Spending

This session made **zero paid requests** and no external provider probes. The actual profile ledger was read without modification and remained:

| Category | USD |
| --- | ---: |
| Historical provider-reported usage at configured rates | 0.093821 |
| Historical unresolved request usage holds | 0.192945 |
| Outstanding unsettled step/historical envelopes | 0.000000 |
| Total committed | 0.286766 |
| Remaining under the existing $5 ceiling | 4.713234 |

These are application estimates/holds, not settled provider invoices. Provider invoices and actual earlier billed request counts were not available. Unknown usage was not released or relabeled as free.

## Live acceptance plan — not executed or authorized

After GUI access and the controlled app journey work, use a new two-source synthetic project in the isolated ArthurLabs profile, retaining `text-embedding-3-small`/1536. Review the actual native disclosure before starting. Models must be OpenAI `gpt-6-luna` for P1/S2/P4, OpenAI embeddings, and Drex `drex-max-v1.1` for S1. Check real request identities, usage, native validation, SQLite persistence, Suggested display, and restart.

The existing Connect All UI offers the remaining cumulative allowance: currently a maximum additional **$4.713234**, under the unchanged $5 profile ceiling, with at most $0.12 per step and $0.96 per batch. That is a hard authorization ceiling, not a predicted two-source cost; no provider invoice is inferred from it. No unrelated project is in scope. Paid OpenAI approval is still required, and desktop access is a separate prerequisite. No paid run should be attempted just because credential files exist.


## Local commits and changed files

Implementation commit: `4a1b94d` — Fix frozen CGv2 application scheduling, provider failures, and graph state. No push, merge, or release was performed. The audit record is committed separately.

- `apps/arthur/src-tauri/src/commands/graph_v2.rs`
- `apps/arthur/src-tauri/src/providers/graph_app.rs`
- `apps/arthur/src-tauri/src/storage/arthurlabs_playground.rs`
- `apps/arthur/src-tauri/src/storage/graph_v2_evolution.rs`
- `apps/arthur/src-tauri/src/storage/graph_v2_evolution_tests.rs`
- `apps/arthur/src-tauri/src/storage/graph_v2_index.rs`
- `apps/arthur/src/features/graph/ConnectionEvidence.tsx`
- `apps/arthur/src/features/graph/ConnectionsScreen.test.tsx`
- `apps/arthur/src/features/graph/use-graph.ts`
- `apps/arthur/src/features/graph/use-graph.test.tsx`
- `apps/arthur/src/features/setup/setup.test.tsx`
- `apps/arthur/src/i18n/bg/cognitive-graph.ts`
- `docs/architecture/cognitive-graph-v2/arthurlabs-playground.md`
- This audit record.


## Rebuilt artifact

Built successfully from implementation commit `4a1b94d` using the ordinary non-fixture debug configuration:

```sh
npm --prefix apps/arthur run tauri build -- --debug --bundles app \
  --config '{"identifier":"dev.kaloyan.arthur.arthurlabs","productName":"Arthur Studio ArthurLabs"}'
```

- Bundle: `/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/apps/arthur/src-tauri/target/debug/bundle/macos/Arthur Studio ArthurLabs.app`
- Identifier: `dev.kaloyan.arthur.arthurlabs`
- Executable: `/Users/kaloyannikolov/Projects/A.R.T.H.U.R-cg2-p6b/apps/arthur/src-tauri/target/debug/bundle/macos/Arthur Studio ArthurLabs.app/Contents/MacOS/arthur`
- Executable SHA-256: `ba1163dcd6e63c563082a4f4cc90aa7ed3844819972121e160d77f1e1bd05d49`
- Executable bytes: `76700984`

This identifies the rebuilt artifact, **not a visually tested or restarted process**. The existing application was not forcibly terminated or made to resume paid work.
