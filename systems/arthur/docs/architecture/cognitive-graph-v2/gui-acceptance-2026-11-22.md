# Arthur Studio — actual macOS GUI acceptance, 2026-11-22

> Historical controlled-provider report. The owner subsequently authorized live inference. See [the live follow-up](live-acceptance-2026-11-22.md) for the real-provider run, reproduced citation/transport defects and fixes. The approval-pending statements below describe the earlier checkpoint.

## Outcome

**Controlled GUI acceptance passed. Live-provider acceptance awaits explicit paid OpenAI approval.** Arthur was opened and controlled through its real macOS interface. Connect All drove the real native worker and SQLite, and a Suggested relationship appeared in both map and list views. Evidence inspection, cancellation/resumption, project switching, revision invalidation, manual links, and application restarts were exercised.

The final running app is **Arthur Studio Connections QA**, on the controlled 40-idea project, showing a current Suggested relationship and the preserved manual link. This is an explicitly controlled-provider build, not live model inference or Trusted qualification.

## GUI access diagnosis and recovery

- Console session was logged in/on-console as UID 501. Arthur, the Codex CLI, and the computer-use helper also ran as UID 501. The desktop was unlocked and visible in a standard screenshot.
- CoreGraphics `CGPreflightScreenCaptureAccess()` and `AXIsProcessTrusted()` both returned true. System Events could enumerate Arthur's real window. No TCC reset or privacy/security change was performed.
- Computer-use ScreenCaptureKit failed on **Finder as well as Arthur**, with `-3811`. Terminating the idle `SkyComputerUseService` normally, resetting the client, and reconnecting did not fix that backend.
- Recovery used the expressly permitted **macOS Accessibility API/System Events** for actual UI actions and `screencapture -l WINDOW_ID` for screenshots. The app window was activated and moved fully onscreen when necessary. No missing owner permission remained for this fallback.
- The failure is isolated to the helper's ScreenCaptureKit capture path, rather than an Arthur-only error, locked session, or globally unavailable screen/Accessibility access. The helper's internal SCStream failure cause remains undetermined; it was not necessary to bypass or repair that service to perform acceptance.
- The old PID 3098 had zero running CGv2 jobs and a cancelled UI state. It was closed through normal application Quit. The rebuilt ordinary app then launched successfully as PID 15048, later 16084; the final ordinary build was tested as PID 96236. Controlled builds were tested through multiple real quit/relaunch cycles; final PID 1645 was observed after the last restart.

The repeatable Accessibility helper is `tools/arthur_gui_ax.swift`. It scopes reads to the chosen app's windows, masks secure fields, and refuses invalid/stale indices. A fresh UI dump was read before deciding actions. React textarea edits used real focus/keyboard input, followed by visual/AX verification and Save revision.

## Fresh native projects

| Purpose | Title | Project ID |
| --- | --- | --- |
| Complete controlled journey | CGv2 Playground — GUI Acceptance (Controlled) | `88b9f9f3-67c4-475e-bf82-31abdb47499a` |
| Fresh real-provider playground | CGv2 Playground — GUI Acceptance (Live Ready) | `c91bdaf6-3b9c-4881-89bd-a0587e3b3f3a` |
| Small live smoke, not run | CGv2 Live Smoke — 2 Synthetic Sources (Awaiting Approval) | `24d39454-c54f-4145-b6f5-9dacf8c36002` |

The controlled project belongs to `dev.kaloyan.arthur.cg2journey`; the other two belong to `dev.kaloyan.arthur.arthurlabs`. The two 40-source projects were created with the exact checked-in corpus, using `NativeRuntime`, native project/capture creation, and native persisted distillation writes. Each began with fresh project/source identities, zero projections/jobs/relationships, and the locked OpenAI `text-embedding-3-small` identity at 1536 dimensions.

The original ArthurLabs and Retest projects and all their attempt/accounting history were preserved. No real credential was copied or changed. The isolated controlled profile uses only the known loopback fixture key; its exporter refuses a non-fixture key. The fixture binary is debug-only and refuses any application identifier other than the designated QA profile.

Both real-provider projects passed **actual UI Graph setup**: Allow cloud embeddings triggered the existing non-inference model metadata preflight, then saved project cloud consent and `available` status. Neither has any extraction job or inference attempt. Their titles do not imply a completed live run.

## Binaries actually tested

All paths below are under `apps/arthur/src-tauri/target/debug/bundle/macos/`, with executable `Contents/MacOS/arthur`.

| Bundle | Use | Executable SHA-256 |
| --- | --- | --- |
| Arthur Studio Connections QA.app | Initial full 40-source worker journey | `41075044d1b092ca1312cf14ce0b60d5639c631e7adef83d7845b76da1cebe2d` |
| Arthur Studio Connections QA.app | Final fixes, revision tests, incremental rerun and restart | `a38785cdd307c67e29889a5ed5f72ec47bbcf890f76dbe760e1d2e9c0f533e4c` |
| Arthur Studio ArthurLabs.app | Final ordinary build, fresh projects, real metadata preflight and disclosure | `52104c839f88c79b77d0e01a9b85a4a2955c77172ed54c592a3bb6121a535b8e` |

The controlled bundle was built with `--features cg2-ui-fixture` and identifier `dev.kaloyan.arthur.cg2journey`. Its generation, embedding, and Drex transports target `127.0.0.1:15492`. The ordinary bundle was built without that feature, with identifier `dev.kaloyan.arthur.arthurlabs`. Both final builds contain the production UI changes committed as `68137ea`; provisioning/harness changes are in `3c4c151`.

## Actual UI journey and processing result

Performed through native UI, not a frontend mock graph:

1. Selected each fresh project and opened Ideas. Observed All 40, opened English “Run ledger ownership” and Bulgarian “Един отговорник за изпълнението”, and read body, original capture, provenance, and revision history.
2. Opened Connections: 40 ideas, zero links. Opened Graph setup and inspected the locked embedding identity and permission state. Settings showed masked OpenAI/Drex configuration and Automatic Connections Off.
3. Clicked Connect All, read the actual disclosure, and cancelled consent without dispatch. Reopened consent and selected Run graph analysis.
4. Observed extraction and embedding progress. Clicked Cancel analysis, observed the cancelled state and retained queue, then reviewed fresh consent and resumed. **Extraction remained exactly 40 calls**, with no repeat extraction on continuation.
5. Switched to the empty Inbox while the worker ran: zero ideas/links and no leakage from the controlled project. Switched back and observed the continuing session.
6. Observed the Suggested relationship appear. Selected it from the list and through the interactive map. Inspected exact English/Bulgarian source quotations, symmetric direction, native source revision IDs, classifier/verifier identities, System One confidence, diagnostic status, and relationship history.
7. Exercised All / Verified / Suggested and map/list controls. Verified hid the diagnostic suggestion. The empty-filter defect below was fixed, rebuilt, and retested in the running app.
8. Created a manual `related_to` connection through the inspector's Add connection form. Quit/restarted; the suggestion and manual connection persisted.
9. Revised the English source through Ideas and Save revision. The obsolete suggestion disappeared from the current graph, the original capture/history remained, and the unrelated manual connection survived. Restarted and checked again.
10. Revised the Bulgarian test source. After the status-refresh fix, the GUI immediately showed two queued sources, matching SQLite, without a restart.
11. Used Evolution → Undo to R1 on the English source. Arthur created R3 and explicitly stated that nothing was deleted; R2's acceptance edit remained in history. Resumed the two changed sources through Connect All. A new current-revision Suggested link appeared; the earlier link persisted as stale and the manual link survived. Restarted again and inspected the final current evidence.

### Full-project baseline

- 40 sources → **82 scripted claims**, with all 40 object and claim projections indexed: **122 vectors**.
- **160 actual worker attempts**, spanning twenty eight-step batches across the deliberate cancellation and continuation. Continuation crossed batch boundaries without new consent. The extra consent was for the deliberate user cancellation/resumption, not an eight-step limit.
- **719 selected candidate outcomes**, all effective and without provider failures. No selected classification request remained unfinished; no eligible source remained queued.
- Loopback HTTP: 40 extraction generations, 40 embedding requests, 263 Drex calls, 719 S2 generations, and two P4 generations (blind reading plus evidence review); 761 input-token preflights. All 1,825 HTTP responses were 200.
- The source jobs correctly finished **partial**, with `candidate_coverage_bounded` as their only coverage reason. The app said “Graph analysis ended with incomplete sources,” not “finished.” This is bounded ranked discovery, not exhaustive all-pairs discovery. No missing vectors, incomplete extractions, unresolved selected candidates, or hidden pending queue were reported as completed.

The providers are deterministic controlled HTTP fixtures; these numbers establish application transport/lifecycle/persistence, not real model accuracy. Native validation and diagnostic P4 gates were not changed or bypassed.

### After revision and restart tests

- Only the two changed sources were extracted again: **42 extraction calls total**, with 168 worker attempts total.
- Current projections contain 83 claims and 123 vectors; old revisions/projections remain historical.
- Native SQLite contains one **stale** prior diagnostic edge and one **Suggested** current-revision edge. No Trusted edge was created.
- The manual link `4822e453-549a-4674-8dcd-4d2f47beef2c` survives.
- Final queue: zero; unfinished classification requests: zero; SQLite quick check: OK. Restart did not send another provider request.

## Reproduced bugs fixed in this follow-up

| Severity | Actual GUI reproduction | Fix and regression |
| --- | --- | --- |
| P2 | A Suggested link existed, but List → Verified said “No connections yet” and recommended running inference. | Distinguish empty filtered results from an empty graph. Uses the existing translated “No connections match this filter.” Verified in rebuilt GUI; ConnectionsScreen regression covers it. |
| P2 | After Save revision, SQLite had a new dirty source but Connections still showed the old “No work can be retried” metadata until restart/analysis. | `useGraph` refreshes native processing when the knowledge collection changes. The hook regression covers new queued work; GUI verified one → two queued sources immediately after another revision. |

No classifier, ontology, router, native permission, evidence check, retry qualification, or monetary ceiling changed. Both UI fixes are commit `68137ea`. Native exporters, deterministic transport fixtures, fixture tests and the Accessibility fallback are commit `3c4c151`.

Verification: **654 frontend tests passed across 50 files**, followed by successful typecheck and production frontend build; **27 focused graph regressions passed**; **2 Python fixture tests passed**; the existing native idempotent provisioning test and all three explicit provisioning exports passed; both final macOS bundles built. Swift Accessibility helper compiled. The full Rust suite was not repeated for these frontend/test-harness changes; the previous audit's five baseline native failures were not hidden, disabled, or claimed fixed.

## Paid usage and live readiness

**No paid inference was initiated.** Two real Graph setup operations used the application's non-inference OpenAI model metadata check. The ordinary profile's diagnostic ledger is unchanged: reported usage at configured rates $0.093821, unresolved historical usage holds $0.192945, and outstanding step envelopes $0. No historical hold was cleared or relabeled as free.

The controlled profile's final $0.017632 is **synthetic usage priced by the application**, not a real provider charge. It has zero unresolved usage and outstanding envelopes. Its pre-existing fixture usage was $0.000106.

The real project embedding metadata/permission checks pass, and required credential files exist. Actual Luna/Drex inference authentication, account quota, and billing readiness remain unproven. General chat is still configured independently; CGv2 retains OpenAI `gpt-6-luna` P1/S2/P4, OpenAI `text-embedding-3-small`/1536, and Drex `drex-max-v1.1`. Diagnostic verification remains Suggested.

### Prepared live smoke — approval still required

Use project `24d39454-c54f-4145-b6f5-9dacf8c36002`: two new synthetic ideas, each stating “The ceramic tile is blue.” Its embedding permission is enabled through the real UI, and it has zero inference attempts/relationships. The actual ordinary-app Connect All disclosure was inspected and cancelled; Run graph analysis was **not** selected.

Expected meaningful path, if P1 returns one claim per source: two P1 generations, two embedding requests, one Drex request, one S2 request as required, and two P4 generations: **8 model/provider requests**, plus five input-token preflights. This is an expectation, not an eight-call hard cap; P1 may return multiple claims.

The unchanged application permits at most **128 priced dispatch admissions per native step**. For this two-source test with no edits or membership/permission changes, the scheduler's extraction/preparation and three-attempt source-generation bounds allow at most eight native steps: a conservative **1,024 priced admissions**, plus at most 1,024 token-count preflights. Stop if source identities/revisions or scope change. The existing per-step envelope remains $0.12, and the exact UI total ceiling is **$4.713234 additional**, within the unchanged $5 cumulative ordinary-profile ceiling. This ceiling is not a cost estimate or an invoice; it must be disclosed in any authorization. No lower session ceiling or request cap should be promised unless it is actually supplied/enforced.

No private P6-B holdout is in scope. A real-provider GO cannot be issued until explicit paid approval and successful execution through the ordinary application.

## Screenshots and evidence

The evidence bundle contains **22 actual Arthur-window screenshots**, native state summary, loopback request log, and verification logs:

[Download the local GUI evidence bundle](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-gui-acceptance.zip)

Selected screenshots:

- [English idea and original capture](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/03-controlled-english-idea.png)
- [Bulgarian idea and original capture](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/04-controlled-bulgarian-idea.png)
- [Connect All disclosure](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/07-connect-all-disclosure.png)
- [Real native processing progress](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/08-native-processing.png)
- [Cancelled session, progress retained](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/09-cancelled-progress-retained.png)
- [Interactive map and evidence](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/14-interactive-map-evidence.png)
- [Rebuilt filter fix in the GUI](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/16-filter-empty-fixed.png)
- [Revision queue refresh without restart](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/18-live-revision-queue-refresh-fixed.png)
- [Ordinary live smoke awaiting approval](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/20-live-smoke-awaiting-approval.png)
- [Final restarted graph, current Suggested evidence and manual link](/Users/kaloyannikolov/.codex/visualizations/2026/11/22/01a203ba-2fd5-7863-8d48-d7b0cbeadc87/arthur-acceptance/22-final-current-suggested-and-manual.png)

No push, merge, deployment, security-setting change, real credential transfer, or historical-attempt reset was performed.
