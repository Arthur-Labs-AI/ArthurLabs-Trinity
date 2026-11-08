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
