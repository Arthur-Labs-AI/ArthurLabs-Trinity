# M05 Schema v10: Migration Plan (T0)

Date: 2026-11-08. Planning only; nothing here is built. This is milestone T0 of `m05-thin-path-scope.md`. It was written after reading the migrator, the candidate SQL files, the observer triggers and every production write site, and it records what that reading found. Items marked UNVERIFIED were not tested.

## 1. Findings that shape the plan

**F1. The observers break every production write unless the write goes through the journal kernel.** Each of the 36 observer triggers starts by aborting with `journal context missing or already sealed` unless a `sync_write_context` row exists. That row is created only by `JournalKernel` (`storage/journal/storage.rs`). `JournalKernel` is not referenced anywhere outside `storage/journal/`. The production code writes to the 12 observed tables directly in nine store files (`capture_store`, `evidence_store`, `identity_store`, `integration_store`, `knowledge_store`, `lineage_store`, `project_store`, `proposal_store`, `relation_store`: about 59 write statements). So a v10 migration that creates the observers would make capture, editing and recall fail on every database, including for people who never turn sync on. That also contradicts scenario S8.

**F2. The import schema is not pure schema today.** `install_candidate` (`sync_store.rs`) runs the DDL and then inserts the `import_candidate` row (local device id and network id) and one `import_members` row per paired device. Those values only exist at pairing time. A migration can create the tables; the rows must be written by a separate enable and pairing step.

**F3. "Installed" currently means "the table exists".** `g3::installed`, `bootstrap_store::installed` and the `foreign` checks in `stream.rs` use table existence to decide whether the import profile is active. After a migration the tables always exist, so those checks need to look at an explicit sync-enabled state instead. UNVERIFIED which call sites would change behavior; the T1 test list below covers this.

**F4. Six SQL files make up the schema, all marked as test-only or "never a migration".** Their names and headers still say "candidate"/"synthetic":

| File | Creates | Depends on |
|---|---|---|
| `m05_v10.sql` | journal core, 36 observers (generated block), guards, quota, derived history | domain tables (v9) |
| `import_candidate.sql` | import ledger (`import_members`, `import_events`, progress, conflicts, collisions, creates, epochs, permissions) | none of the others |
| `import_profile.sql` | commit proofs, `import_heads`, bootstrap units and chunks, lifecycle, recall suppression | `import_events`, `import_members` |
| `enrollment_candidate.sql` | device identity, registry, members, enrollments, abuse counters | none |
| `enrollment_e2.sql` | network pin, enrollment clock, origin seals, originals, quarantine | enrollment tables, `import_events` (UNVERIFIED which) |
| `signed_profile_candidate.sql` | original signatures, pending signatures, trusted baselines | `sync_bundles`, `import_events` |

A proposed single-step order is the table order above, with the signed profile last. UNVERIFIED: apply them in that order in a test before relying on it.

**F5. The migrator is sound for one more step, with no backup.** `migrate_with` runs each step in its own transaction and bumps `user_version` inside it, so a failed step leaves the database at v9 (fault points are already tested). A newer database opened by an older app is refused (`schema version N is newer than the supported version`). So a downgrade is impossible, and there is no backup step today.

**F6. Seven test files pin version 9** (`SCHEMA_VERSION == 9` in `writer_tests.rs`, `m05_v10_tests.rs`, `signed_profile_fault_tests.rs`, `sync_tests.rs`, `sync/security/tests.rs`, plus `capture_store.rs`, `migrations.rs`), and seven fixtures append `m05_v10.sql` by hand as step 10. The reviewed DDL blocks in `m05-journal-migration-proof.md` are pinned by a drift test.

## 2. Two ways to handle F1

| | A. Route every production write through the kernel | B. Migrate the tables only; install the observers when sync is enabled |
|---|---|---|
| What changes | The nine store files call kernel writers. `writers.rs` already has about 30 adapters that mirror the store operations. | Migration creates tables, guards and quota. Enabling sync creates the observers and activates the journal; disabling drops them. |
| Non-sync users | Pay the journal cost on every write, always. | Unchanged from v9. S8 holds by construction. |
| Risk | Highest: every write path in the app changes at once; a miss aborts a user's write. | Lower: the app's write paths stay as they are. New risk: writes made while sync is off are not journaled. |
| Open problem | None beyond the size of the change. | Turning sync off, using the app, and turning it on again leaves the journal behind the domain tables. The existing first-activation mechanism (legacy baselines in `temp.sync_legacy_view`) is the likely answer, but re-enable was not designed or tested (UNVERIFIED). |
| Recommendation | The eventual state, not the first release. | **Recommended for v1.** |

## 3. Plan for T1 (schema v10 activation), assuming B

1. **One migration step.** `STEPS` gains `(10, SCHEMA_V10)`, composed of the six files in the order above (observers excluded from the migration text and kept as the generated block that enable-sync installs; the generator stays the single source). Rename the files and rewrite their headers: no "candidate", "synthetic" or "never a migration". Table names like `e_*` and `e2_*` stay for now (renaming them is wide churn for no behavior gain).
2. **Separate schema from state.** `install_candidate` splits into the migration (DDL) and `enable_sync(local_id, network, members)` (rows, observers, journal activation with the anchor file). Replace the table-existence checks (F3) with an explicit enabled flag.
3. **Backup before the step.** Before applying step 10 to a v9 database, write a copy next to it (`VACUUM INTO` or a file copy), keep it until the next successful start of the new version, and say in the release notes that downgrading needs that copy. Test with a v9 fixture built from real app data.
4. **Disable and re-enable.** Disable drops the observers and keeps the journal and pairing state. Re-enable runs the reconcile described in F1 (B). This needs its own differential test: write while disabled, re-enable, and check the journal and domain state agree.
5. **Tests.** Update the version pins to 10 and replace the seven hand-built fixtures with the real `STEPS`; add: v9-to-v10 upgrade keeps every existing row; the app works with sync off after the upgrade (S8); a failed step 10 leaves a working v9; enable, disable, enable round trip; the activation cost at 80,000 rows runs off the main thread (about 16 seconds measured, so it needs progress and cancellation).
6. **First hosted CI run** on the branch at this point, so the migration is checked on a clean machine.

## 4. Decisions needed from the owner

1. **Observers: A or B?** Recommended B (install on enable). A is cleaner long term and a much larger first change.
2. **Re-enable semantics.** After sync has been off, may the app reconcile automatically (recommended, if the test in step 4 passes), or must the user pair again?
3. **Backup retention.** Keep the v9 copy until the next start of the new version (recommended), for a fixed number of days, or until the user deletes it?
4. **Pairing review.** Who performs the independent review of the pairing design, and by when. Live pairing stays development-only until then.
5. **Product rules for T6**, which T2 and T3 will need as constants: how long an unpaired invitation lives, what the user sees when a device is revoked, and whether sync starts on or off after pairing.

## 5. Not decided here

The checkpoint and pagination design for histories over 64 events, the Android work (T5), and the screens (T6) are unchanged and stay as scoped in `m05-thin-path-scope.md`.

## 6. Decision recorded 2026-11-08: option A (route every production write through the kernel)

The owner chose A. Observers are therefore part of the v10 migration and always on; every write to the 12 observed tables must run inside a journal write context. This replaces the B-specific parts of section 3 (observers installed on enable, the disable and re-enable reconcile). The shared parts (single migration step, schema/state split, backup, version pins, first CI run) stand.

### 6.1 What the code reading says about doing A

- The kernel needs the store only for its connection lock (about eight uses in `journal/storage.rs`), but `JournalKernel<'a>` borrows `&'a CaptureStore`, so the store cannot own one. Fix: split out an owned `JournalCore` (state, limits, anchor path) whose `run` takes the connection mutex as an argument; `JournalKernel<'a>` stays as a thin wrapper so the existing tests and their `JournalKernel::activate(&store)` calls keep working.
- Production writes go through about 25 transaction sites in nine store files plus the composed `CaptureStore::write` used by the distillation pipeline. The `*_in(connection, ...)` functions the kernel adapters (`journal/writers.rs`, about 30 of them) already call exist for exactly this, so most store methods can keep their public signature and change how they open the transaction.
- A composed write (distillation run, decisions, revisions, evidence, pending claims) is one transaction today and becomes one journal event. That matches the event model but must be checked against the per-event limits (64 operations, 4 MiB) for large distillations. UNVERIFIED.

### 6.2 New risk that A creates, and the proposed rule

If the journal cannot be used (activation verification fails, anchor mismatch, `usable=false` after an uncertain commit), the observers still abort every write, so the user could not capture anything. A bug or corruption in sync would block the core product. Proposed rule, needs owner approval: **sync must never block capture.** On a journal failure the app enters a recovery mode that drops the observers, keeps accepting writes, records that the journal is behind, and rebuilds on the next healthy start by the reconcile described under option B in section 2. So A still needs that reconcile; it is the failure path instead of the disable path.

### 6.3 Phases for T1 under A

Each phase is its own commit with the full suite.

1. **P1: decouple the kernel from the borrow.** `JournalCore` owned by `CaptureStore` behind a `OnceLock`; no behavior change; the existing suite is the proof.
2. **P2: one write choke point on `CaptureStore`.** `journaled_write(work)` runs the closure in the kernel when the journal is active and in a plain transaction when it is not (before the migration, and in recovery mode). Still no store method changed.
3. **P3: route the simplest paths** (projects, captures) and add a test that proves each routed method produces exactly one event with the same domain result as before.
4. **P4: route the remaining store files** one at a time (relations, evidence, knowledge, lineage, identity, proposals, integration), each with the same per-method test; then the composed pipeline write.
5. **P5: guard against misses.** A test that opens a v10 database, runs every public `CaptureStore` write method, and fails if any aborts with `journal context missing`; plus a test that lists all `INSERT/UPDATE/DELETE` statements on observed tables in non-test code and requires each to be under the choke point.
6. **P6: the migration itself.** `STEPS` gains step 10, the schema/state split, the backup, version pins, activation at startup with the anchor file, and the recovery mode from 6.2. Only now does a real user database change.

P1 to P5 can be done and tested on databases built by the existing test fixtures without touching the production schema version, so the risky one-way change (P6) comes last and is already covered.

### 6.4 Decisions still open

1. Approve the rule in 6.2 (recovery mode keeps writes working when the journal fails).
2. Backup retention, pairing reviewer and the three product rules from section 4 (unchanged).

### 6.5 Progress

P1 done 2026-11-08: `JournalCore` (state, limits, anchor path) is separate from `JournalKernel<'a>`; `JournalCore::activate(conn, ...)` and `JournalCore::run_inner(conn, ...)` take the connection mutex as an argument and borrow nothing, so a `CaptureStore` can own one. `JournalKernel` is a thin wrapper that dereferences to the core, so tests and writers are unchanged. Suite: 1402 passed, 0 failed.

P2 done 2026-11-08: `CaptureStore` owns a `JournalSlot` and exposes `activate_journal(limits, anchor_path)`, `journal_active()` and `journaled_write(work)` (`journal/choke.rs`). With the journal on, each call is one kernel event (domain steps run through `with_domain`, so a failed step rolls the whole event back); with it off, the call is a plain immediate transaction. Errors keep their type: `JournaledError::{Domain(E), Journal(JournalFailure), Database}`. `JournalFailure` names why the journal refused (unavailable, storage full, storage I/O, uncertain commit, rejected). Tests (`choke_tests.rs`): plain path, one event per call, rollback leaves no event, an unrouted write on a v10 database is refused (the P5 risk, pinned), activation is idempotent. Open item for P6: production `Limits` still has no approved storage reserve (`reserve: None` is rejected as policy-pending); only `Limits::candidate()` exists, and it is test-only. Suite: 1407 passed, 0 failed.

P3 done 2026-11-08: `create_project`, `rename_project`, `archive_project`, `restore_project`, `move_capture`, `move_knowledge_object` (`project_store.rs`) and `create` (`capture_store.rs`) go through `journaled_write`; `JournaledError::flatten` folds the result back into each method's own error type (journal storage-full and I/O keep their SQLite codes). `set_active_project` stays unrouted on purpose: `active_project` is local state, not one of the 12 observed tables, so it needs no journal context (the P5 guard must list it as an exemption). Tests (`routed_writes_tests.rs`): on a journaled store each effectful call is exactly one event, an idempotent repeat (archiving an archived project) and every failed call record none, and a plain store and a journaled store end in the same state after the same sequence. Suite: 1410 passed, 0 failed.

P4a done 2026-11-08: routed through `journaled_write`: `create_relation`, `record_relations` (relation_store), `record_distillation` (knowledge_store), `apply_integration` (integration_store), `attach_revision_evidence` (evidence_store), `update_object`, `create_revision_from`, `merge_revisions`, `revise_from_capture`, `revise_if_current`, `restore_revision` (lineage_store), and, through a new `in_identity_write`, `record_identity_decision`, `stage_uncertain_claim` and `insert_proposal`. Two paths that used to commit only on a fresh result (`record_distillation` when already distilled, `apply_integration` with a stale focus) write nothing on the other branch, so routing them records no event there. Test (`routed_writes_tests.rs`): edit, branch, restore, distillation and relation are one event each, and repeating a distillation or a relation records none. Suite: 1411 passed, 0 failed.

**P4b, still open: the writes that change claim or proposal state.** `accept_pending_claim`, `separate_pending_claim`, `defer_pending_claim`, `reopen_pending_claim`, `review_revision_proposal`, `resolve_unresolved_claim` and the distillation pipeline's composed write (`in_identity_transaction`, used by `distillation/evolution.rs`) still use plain transactions, so on a v10 database with the observers they would abort. The kernel requires a registered review context for each such transition (action, method, resulting revision), which today only the `Writers` adapters in `journal/writers.rs` supply. Two ways to do it:

1. Call the existing `Writers` adapters from the store methods when the journal is on. One implementation of the review logic, but `WriterError` is lossy (`IdentityStoreError::Invalid(String)` becomes a bare `IdentityFailure::Invalid`), so callers that read error messages or variants would see less detail. Fix: add lossless variants to `WriterError` that carry the original error.
2. Move the registration into shared helpers that take a `WriteScope` (a new `register_review`), and have both the adapters and the store methods call them. No error loss, but a larger refactor of `writers.rs`.

Recommendation: option 1 with lossless error variants for these methods, because the adapters are already differential-tested against the reducer, and the pipeline composition (`apply` in `evolution.rs`) can then be wrapped as one adapter call. UNVERIFIED: whether a whole distillation with auto-applied revisions fits one event under the 64-operation and 4 MiB limits.

P4b done 2026-11-08 (option 1, reuse the adapters): with the journal on, `accept_pending_claim`, `separate_pending_claim`, `defer_pending_claim`, `reopen_pending_claim`, `review_revision_proposal` and `resolve_unresolved_claim` run the `Writers` adapters (`journaled_*` in `journal/writers.rs`), which register the review contexts the kernel requires; with it off they keep their plain transactions. `WriterError` gained `IdentityStore(Arc<IdentityStoreError>)` so the original error survives (`into_identity_error`, `into_review_error`); two writer tests that matched the old lossy variant now accept both. `in_identity_transaction` is itself journaled, which routes the distillation pipeline's composed write (`evolve_capture` registers no review context, so a plain journaled write is equivalent); `record_identity_decision`, `stage_uncertain_claim` and `insert_proposal` use it. Tests: approve, reject, defer then reopen, keep separate and resolve-defer give the same end state as the plain path and record at least one event; a failed review keeps its original error (`ReviewError::NotFound`, `IdentityStoreError::NotFound`) and records no event. Not tested: the distillation pipeline write end to end, and whether a large distillation fits one event (64 operations, 4 MiB). Full suite before the writer-test fix: 1412 passed, 2 failed (the two matches above); after it, `writer_tests` 35 passed.

P5 done 2026-11-08: two guards. Dynamic: `p5_public_api_on_a_journaled_v10_store_matches_v9_and_leaves_a_verifiable_log` (`writer_tests.rs`) runs the existing parity scenario through the PUBLIC store API with the journal on; every routed writer works on v10, errors and domain rows equal v9's, and the log replays and verifies (`audit`). Static (`routing_guard_tests.rs`): write SQL on the 12 observed tables may appear only in 22 reviewed connection-taking helper functions across the nine store files; direct transactions in the stores are limited to `set_active_project` (local state, not observed) and the plain fallbacks of `review_revision_proposal` and `resolve_unresolved_claim`, which must try the journaled path first (checked); no other source file writes those tables. A mutation check (an injected unrouted delete) made the static guard fail. Limits of the guards: they pin the shape of the code, not every call site, and the importer writes through scoped grants rather than literal SQL, so it is outside this scan. Suite: 1418 passed, 0 failed.

P6 remains: the migration itself, the schema/state split, the backup, the activation at startup with the anchor file, recovery mode (6.2), the production storage reserve in `Limits`, and the first hosted CI run.

### 6.6 P6 done 2026-11-08 (on the branch; not released)

**What changed.** Production schema is now v10. `STEPS` has ten entries (`SCHEMA_V10` = `m05_v10.sql`: the journal, the 36 generated observers, quota, derived history). `CaptureStore::open_connection` migrates, takes a consistent v9 backup first, then activates the journal (`Limits::production()`, anchor file `journal.anchor` in the data root). From here every authoritative write runs through `journaled_write` or a `journaled_*` adapter.

**Findings the whole-suite run produced.**
1. A real bug, fixed: the sync codec validated any field whose name ends in `_id` as a UUID, including `model_id`. Production writes `jev-1.13.0`, so with the journal on, every real identity decision would have been rejected and the distillation pipeline could not commit. `model_id` is now a free-form label (`sync_api/codec.rs`).
2. Activation can fail on legacy data (a row the codec cannot represent). With observers installed that would make the database unopenable, so recovery mode exists (below).
3. Two-step legacy flows (a system revision followed by a separate evidence attach) are rejected by the journal by design; production uses the single-event pipeline, and the tests that exercise the legacy flow now use a v9 store.

**Recovery mode ("sync must never block capture").** If the journal cannot start, or a write is rejected for a journal reason (unrepresentable data, over quota, journal lost its footing), the store drops the 36 observers, records `sync_recovery(reason, at)`, and the same write is retried as a plain transaction (the failed attempt rolled back; the adapters return `None` so their plain path runs). The record survives restarts: a recovered database stays journal-off. Storage-full, storage I/O and uncertain-commit errors are not treated as journal failures and are returned as errors. Store write closures became `FnMut` and clone their inputs so the retry can run them again.

**Backup.** Before a v9 database is upgraded, `arthur.db.v9.bak` is written with `VACUUM INTO` (skipped when it already exists or the database is new); a failed backup refuses the upgrade. An older build cannot open v10, so this copy is the only way back. Retention is undecided (kept indefinitely for now).

**Tests.** `recovery_tests.rs` (open-time and runtime recovery, claim transitions, domain errors do not trigger it), the runtime upgrade test now covers a real populated v9 to v10 upgrade with the backup, and the migration-proof tests moved to the ten-step list. Suite: 1422 passed, 0 failed, 33 ignored; architecture tests 88/88; `cargo fmt --check` and library clippy clean. Many store-level fixtures moved to `open_v9_in_memory()` / `open_v9()` because they seed rows by raw SQL, use fake ids or exercise the legacy flow.

**Not done or not verified.**
- Recovery is one-way: a recovered database stays journal-off. There is no repair that re-enables the journal, and re-activating after observers were dropped (the journal would be behind the domain tables) was not designed or tested.
- The journal has finite budgets (256 MiB of payload, 64 MiB of metadata, and the unbuilt checkpoint design for 64 bootstrap events). A heavy user who reaches them silently drops into recovery and sync can no longer be enabled for that database. This is a ship blocker for sync as a feature, though not for capture. The production metadata reserve (1 MiB) is provisional.
- Per-write cost was not measured: every write now has an event, a hash chain step and an anchor file write.
- Not run: hosted CI, the Android build, `npm run typecheck` and the frontend suite. The Android instrumentation files were edited by the same scripted replacements and only compiled for the desktop target.
- The distillation pipeline's single combined write is tested through the existing evolution tests (they all pass with the journal on), but a very large distillation against the 64-operation and 4 MiB event limits was not tested.

### 6.7 Evidence on a physical device (2026-11-09)

Device: Samsung Galaxy S22 (SM-S901B), arm64-v8a, Android API 36, USB debugging; laptop Windows 11 on the same Wi-Fi (an iPhone hotspot, Private profile). Branch at `fd5e2d8` plus `188371f`.

- **CI:** `m05.yml` run 42513072899 on the branch passed (one Windows job: check, fmt, clippy, 1422 library tests, architecture tests, `arthur:check`). It does not build or run anything for Android.
- **Android build:** `verify-identity.ps1 -Target aarch64 -BuildOnly` passed (JDK 21 from Android Studio, NDK 29.0.14206865). Needs `JAVA_HOME`, `ANDROID_HOME` and `NDK_HOME`; none were set on this machine.
- **On-device identity suite:** 49 instrumentation tests passed on the phone. The first run had one failure, `eb20_actual_identity_cannot_open_production_trust`: the Android-only scenario still asserted `user_version == 9` (my earlier search missed `== 9,` on its own line). Fixed in `188371f`.
- **Network probes:** `verify-network.ps1` passed 4/4 only once the phone was a Wi-Fi client. While the phone hosted the hotspot, `r4_actual_owned_socket_selected_network_binding` failed because Android exposes no bindable Wi-Fi network in that mode.
- **Cross-device (laptop 172.20.10.7, phone 172.20.10.6):** `verify-cross-device.ps1 -Physical` passed both phases: pinned mutual TLS 1.3, exact bidirectional originals and rows, pending receipts 2 then 0, both process restarts, persisted OS public keys, no duplicates, no ADB reverse data path.

**What this does and does not show.** The journal-active v10 build runs on a real ARM64 device, and the existing laptop-to-phone transport and ledger qualification still passes after the cleanup. It does not show the app syncing: those scripts drive a test ledger profile (`m05-ledger-candidate`), not the app's journal, and the journal on a phone with real user data, the v9 to v10 upgrade and recovery mode on Android were not exercised.

**Harness caveats.** `verify-cross-device.ps1` assumes PowerShell 7. On Windows PowerShell 5.1 it fails for reasons unrelated to the code: a `cargo` stderr redirect under `$ErrorActionPreference='Stop'`, an empty `ExitCode` for a hidden `Start-Process`, and native output decoded in the console codepage (this corrupted non-ASCII row text from the phone and looked like a data mismatch; hashes and bytes were identical). The passing run used a temporary copy with those three workarounds; the repo script is unchanged. Also, the LAN mode needs `verify-network.ps1` to be run first, because the LAN tests live in the separate `qualification-network` source set. The dedicated test packages `dev.kaloyan.arthur.identitytest` and `.test` remain installed on the phone.

### 6.8 The v9 to v10 upgrade and recovery on the physical device (2026-11-09)

Two scenarios were added to the Android instrumentation (`security_android_instrumentation.rs` cases 51 and 52, Java hooks in `NativeIdentityBridgeTest`) and passed on the Galaxy S22 (arm64-v8a, Android API 36) with the rest of the suite: 51 of 51 tests, 0 failures, 0 skipped (Gradle result file; the two new tests took 0.34 s and 0.22 s).

- **Upgrade (51).** A v9 database is built on the phone with the public store API (a project, a capture with Bulgarian text and an emoji, a distillation into two objects, an edit). The app's own opener (`NativeRuntime::acquire`) then upgrades it. Verified on the device: `user_version` 10; every capture and object identical to before; `arthur.db.v9.bak` exists, opens as v9 and equals the original; the journal is active; one new write is exactly one `sync_bundles` row; after a restart the journal and data are intact, the bundle count is unchanged and a further write adds exactly one.
- **Recovery (52).** The same data plus a capture whose id is not a UUID. Verified on the device: the app still opens; the status is `recovery` with reason `start_failed` and a time; the observers are gone; user-visible data is unchanged; a new capture succeeds; the backup exists; the recovery survives a restart and writes still work.

**What this closes.** The one-way schema change and the recovery path have now run on real ARM64 hardware with the Android SQLite build, not only on Windows.

**What it does not.** The data is a small synthetic set built through the app's API, not a real user's history: no large database, no low-storage condition, no interruption of the upgrade mid-way, and no measurement of how long the upgrade takes on a populated phone database (the desktop figure of about 200 microseconds per row for activation was not re-measured on the device).

The routing guard (`routing_guard_tests.rs`) now exempts file names containing `instrumentation`, because the Android harness seeds a legacy row with literal SQL; those files refuse to compile in release builds.

