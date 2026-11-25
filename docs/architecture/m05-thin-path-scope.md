# M05 Thin End-to-End Path: Scope

Date: 2026-11-08. Branch `cleanup/m05-remove-g4-physical-admission`. Scope only; nothing here is built.

**Goal.** One real capture made on the phone appears on the desktop, with identical id, content, source, timestamp and project, through the real app: pairing by QR code, real transport, real storage. Sync can be switched off and capture, recall and editing keep working (scenarios S1, S6, S7, S8 of the inventory). This is the smallest slice that exercises everything that is now dormant.

**Out of scope for the thin path** (each already has a design or a deferral): history pagination and compaction beyond 64 events, proposals/identity/review replication in the UI, more than two devices, background scheduling, conflict-resolution screens, trusted-tip activation verification, LAN route simplification.

## 1. Where it stands

| Layer | State |
|---|---|
| Journal, importer, signed originals, baseline snapshot, TLS transport, pairing proof and QR codec | Built and tested in Rust (1402 tests). Windows keys and Android keys exercised in tests. |
| Production schema | v9. The sync tables are installed by tests only. |
| App surface | None: no Tauri command, no `ArthurClient` sync contract, no UI. The command list in `lib.rs` has no sync entry. |
| Pairing | Closed (`N1_AUDIT_PENDING`): no QR rendering, no scanning, no live listener or dialer. |
| Android | No sync piece has run on a phone since R9 was removed. The baseline emulator scenario does not exist. |

## 2. Milestones

Sizes are relative effort (S, M, L), not calendar estimates. Each milestone ends in something that can be run and has its own tests.

**T0. Decisions (blockers, no code).**
- Order of the schema fold: the production v10 migration is designed first, including how `import_candidate.sql`, `signed_profile_candidate.sql`, the enrollment files and `import_profile.sql` become numbered steps, and what the catalog tests and the reviewed DDL doc then pin.
- Independent review of the pairing design: who reviews it and when. Live pairing cannot be enabled before it.
- Product rules the owner still has to give: how long an unpaired invitation lives, what the user sees when a device is revoked, whether sync is on by default after pairing.

**T1. Schema v10 activation (L).** One migration (step 10) that creates the journal and import schema; `STEPS` goes from 9 to 10; upgrade from v9 on a real database keeps all existing data; the journal kernel is activated at startup behind a switch that defaults to off. Done when: a v9 database upgrades, the app starts with the switch off and behaves exactly as before, and the existing catalog and migration-proof tests are updated deliberately (they pin `SCHEMA_VERSION == 9` today). Risk: highest. This is a one-way change to user data, so it needs a backup/rollback story and a fixture of a real v9 database.

**T2. Sync service and status contract (M).** A small Rust service that owns enable/disable, the paired devices, the last sync state and errors, plus the `ArthurClient` types (types first, then behaviour) and four Tauri commands: status, enable/disable, start pairing (issue invitation), accept pairing (scan result). Done when: the frontend can call them against a fake transport, and disabling sync leaves capture, recall and editing untouched (S8, tested).

**T3. Pairing end to end on desktop (M).** Issuer side renders the `ARTHUR1:` QR code from the already-written codec; the scanner side takes the decoded text; the live listener and dialer are opened behind the review gate for development builds only. Done when: two desktop instances pair through the real endpoint, the enrollment ledger records both, and revocation closes the session.

**T4. Sync loop (M).** Wire the existing engine to the service: on pairing and on a manual "Sync now", exchange events, apply them, show progress and errors (no silent failure). Done when: a capture on instance A appears on instance B with identical fields, replaying creates no duplicates (S1, S2), and an interrupted sync resumes (S6), all through the app commands rather than test fixtures.

**T5. Android (L).** Camera scanning for the QR code; the Keystore-backed device key and the JNI bridge verified on an emulator, then on a physical ARM64 phone; the baseline-snapshot emulator scenario written (the old `signed-history` one was removed with R9); the foreground/background rule for a sync (v1: only while the app is open). Done when: the phone-to-desktop capture works on a real phone over the home network, and the isolation scripts pass. Risk: this is the least proven area; expect the first real runs to find problems in the JNI bridge and in network-change handling.

**T6. Product pass (S to M).** Screens for sync status, paired devices, revoke, and "Sync is off"; error wording; the privacy statement that credentials never enter payloads (S7); a manual acceptance script for S1-S9. Done when: a person who has not seen the code can pair two devices and sync a capture using only the UI.

## 3. Order and dependencies

T0 first. T1 before everything else touching data. T2 can start as types in parallel with T1. T3 needs T1 and T2; T4 needs T3; T5 needs T4 on desktop first and can start its camera and emulator work alongside T4. T6 last. The critical path is T0, T1, T3, T4, T5.

## 4. What stays honest

- Hosted CI has never run on these commits; the first push is part of T1 so that the migration is checked on a clean machine.
- The 64-event bootstrap and 256-event signed-origin caps still apply, so the thin path is for a new pair with little history; the checkpoint design is the follow-up before real long-lived use.
- Import speed (about 50 ms per received event) is unprofiled; measure in T4 before promising behaviour for large syncs.
- Pairing stays development-only until the independent review is done; shipping to the public is gated on it, not on this scope.

## 5. Proposed first action

Start with T0 (a one-page migration plan) and T2's types, because neither changes user data and both unblock the rest.

## 6. Progress

**T1 (schema v10 activation)** is done on the branch: see `m05-v10-migration-plan.md` sections 6.5 to 6.7.

**T2, slice 1 (2026-11-09): a read-only `get_sync_status` command.** Rust: `CaptureStore::sync_status()` (`storage/journal/status.rs`) and the command `commands/sync.rs`, registered in `lib.rs`. Contract: `SyncStatus` and `isSyncStatus` in `packages/contracts/api.ts`; `fetchSyncStatus` in `tauri-ipc.ts`; `ArthurClient.getSyncStatus()` on the desktop, mobile and preview clients. It reports only what is true today: `journal` is `active`, `recovery` (with a coarse reason `start_failed`, `write_refused` or `unknown`, and a time) or `off`; `pairing` is always `unavailable`, `pairedDevices` is 0 and `lastSyncAt` is `null`. It starts no network activity and exposes no way to start a sync. Tests: Rust (all four journal states, the serialized shape, the reason surviving a restart), client (IPC round trip for desktop and mobile, 13 malformed or inconsistent payloads rejected, preview reports `off`), and the architecture test that every IPC command matches a Rust handler. Suites: Rust 1427 passed, frontend 565 passed, architecture 88/88.

Still open in T2: enable and disable, the paired-device list, and start/accept pairing. Each needs a stored sync state (a schema step after v10) and, for pairing, the independent review and the live endpoint, so they are not started.

**T2, slice 2 (2026-11-09): a Sync section in Settings (desktop and phone).** `SyncSettings` (`features/settings/SyncSettings.tsx`, hook `use-sync-status.ts`) reads `getSyncStatus()` once and shows only what is true: "Using Arthur on more than one device is not available yet."; whether the private change record is being kept; if it stopped, a plain sentence (no internal terms) that captures, recall and editing are unaffected, a coarse reason and the date; "Other devices: None paired"; "Last sync: Never". It has no control: no button or switch. The copy deliberately avoids "syncing with / sync is ..." because an existing test (`mobile.test.tsx`, "says only what is true") forbids Settings from implying sync works. The preview client takes a `syncStatus` option so each state can be tested. Frontend 573 passed (8 new), architecture 88/88, `arthur:check` (tests, typecheck, build) clean. Wording for the recovery state was chosen here and is open to your review.

## 7. Owner decisions received 2026-11-09

1. **Independent review of the pairing design: nobody will do one.** The owner accepts that risk. Consequence for the build: the pairing proof, QR codec and enrollment ledger were designed and tested internally only. Live pairing stays off by default and will be enabled only by the pairing work itself; this is a recorded acceptance of risk, not a finding that the design is sound.
2. **Invitation lifetime: 5 minutes.** A **revoked** device needs a fresh invitation (a new QR code, again valid 5 minutes) to rejoin.
3. **Sync starts OFF** (this is what `SyncSettings` defaults to).
4. **Direction of updates (for the sync loop, not built yet): "the device with the newest changes updates the other"**, e.g. if the newest changes are on the phone, the PC's database updates from the phone. This must be reconciled with the standing rule that nothing is ever overwritten or deleted: concurrent edits keep both revision branches, and a user relation is never overwritten by a model relation. Proposed reading: the newer device's events are sent and applied first (it is the source for the exchange), but divergent edits on the other device are kept as branches, not discarded. To be confirmed with the owner before the sync loop is written.
5. **Order of work:** stored sync state with enable/disable first, then pairing on desktop.

**T2, slice 3 (2026-11-09): stored sync state and enable/disable.** `sync_settings.rs`: a small JSON file (`<data>/sync/settings.json`), default OFF, persisted before the switch changes, and a missing or damaged file means OFF (only an object with exactly `{"enabled": <bool>}` counts: a bare list like `[true]` is rejected, a case the existing evolution setting's parser would accept). It was kept as a file, like the other settings, to avoid another one-way schema step; the paired-device list will live in the database with the pairing work. Command `set_sync_enabled(enabled)` returns the new status; turning ON needs the change record to be running (`journal_unavailable` otherwise), turning OFF always works (also after the change record stopped), a failed save is `not_saved` and leaves the switch alone. It stores a choice only: no network activity, no pairing. Contract: `SyncStatus.enabled`, `SyncError` (`journal_unavailable`, `not_saved`); client `setSyncEnabled` on desktop, mobile and preview. UI: one switch in Settings, "Prepare this device for sync", off by default, with copy that says pairing is not available yet and nothing is shared; disabled while the change record is not running. Tests: Rust 1434 passed (new: the setting's fail-closed parsing and persistence, the command rules, serialization), frontend 582 passed, architecture 88/88, `arthur:check` clean.

**Known intermittent test (not from this work):** `IdeasScreen.test.tsx` "says so when the original text cannot be found" passes and fails on alternating runs, including on the commit before this change; it waits the default 5 seconds for an alert. It needs its own look.

## 8. T3 (pairing on desktop): what exists, what does not, and the order (2026-11-09)

Reading the code before starting showed that the pieces of pairing exist and are well tested **separately**, but the ceremony has never existed as a flow between two devices:

| Piece | State |
|---|---|
| Enrollment ledger (`enrollment_store.rs`: issue, reserve, attempts, record proof, approve, consume, receipt) | Database-backed and thoroughly tested, but named and installed as a fixture (`issue_fixture`, `NetworkRegistry::candidate`; the `e_*` and `e2_*` tables are installed by tests, not by a migration). Lifetime is 120 seconds; the owner chose 5 minutes. |
| Possession proof (`possession.rs`) | Was a lab shortcut: one call ran both directions. **Now split into per-role halves** (step 3a below). |
| Channel-binding context (`composition.rs`) | Built from the lab TLS channel (`tls_lab::LabChannel`), not from a real session. |
| Pending device (`lab::QualifiedPending`) | Built from the lab channel plus the combined proof. |
| Transport | `ClosedLan.listen/dial` always refuse; real sockets exist only in qualification code (`native_io_lab`, `tls_socket_lab`). |
| Wire messages, issuer and joiner services, commands, UI | Do not exist. |
| Production schema for the registry, enrollment and membership tables | Does not exist (the files are test-installed), so no membership can be stored by a real build yet. |

**Steps**
- **3a. Role-separated possession proof. DONE** (this commit): `JoinerSide::{new, proof, confirm}` and `Verifier::answer`; `authenticate` is kept as a test oracle built from the same parts. New two-party cases check that each side ends with the same approval digest, and that a wrong secret, a replayed proof, a reflected tag, a bent tag, and a wrong enrollment or issuer are all refused; they also run on the phone through the existing scenarios 19 and 20 (not re-run on the device yet). A mutation check (the issuer skipping the proof verification) makes the suite fail.
- **3b. Binding from a real TLS session** (done: `SessionFacts` and `binding` in `composition.rs`): produce the context digest inputs (both public keys, exporter value, nonces) from the production TLS session instead of the lab channel.
- **3c. Wire protocol and state machines** (done: `storage/pairing_ceremony.rs`, tested between two real device identities in `security_pairing_ceremony_tests.rs`; lifetime is 300 s): versioned, size-limited messages (joiner hello, issuer challenge, proofs, pending, decision with the signed grant) and the issuer and joiner drivers over an abstract stream, tested between two in-process instances; lifetime changed to 5 minutes (ledger constant and its tests).
- **3d. Production schema (v11)** (done on Windows: `storage/m05_v11.sql`; the Android pins are updated but not yet run on the phone): the device identity, network registry, pairing ledger, genesis pin and origin-seal tables, tables only (12 of them, all empty). The import and signed-profile tables are NOT in v11: they belong to the sync loop and get their own step then. The test installers are gone; the journal accepts schema 10 and above; the registry opens on every database, while live pairing and the LAN transport stay closed. Still to do: an on-device upgrade test of v10 to v11. One more one-way step for user databases, with its own backup (the v9 backup rule already covers pre-journal databases only).
- **3e. Production pairing endpoint** (done on Windows: `storage/pairing_endpoint.rs`, tested over real loopback TCP and TLS 1.3 with two real device keys): `PairingHost` (the admin device; listens only while one invitation lives, one connection at a time, closes on pairing, refusal, the 5 minutes, ledger lock or cancel, and erases the secret) and `join` (dials the QR addresses, pins the issuer key from the code). TLS pins the issuer on the joiner side and accepts any well-formed P-256 key on the issuer side; the ceremony binds the joiner key and the TLS exporter into the proof and the approval. Only local-network addresses are served or dialled. Nothing starts it yet except a call from the app (3f). Not yet run on the phone. Known simplification: each hosting start runs the ledger startup, which resets the device-wide attempt counters; the per-invitation limit of five attempts stays.
- **3f. Commands and screens**: laptop side done on Windows (`commands/pairing.rs`: `start_pairing`, `get_pairing_status`, `decide_pairing`, `cancel_pairing`; Settings > Sync > "Add a device" shows the code as text with a 5-minute countdown, asks the person to approve by the device name and key fingerprint, and a finished or refused code is gone for good). Needs the sync switch ON. The code is entered by pasting text; a QR image and the Android camera scan are NOT built (no QR library is in the dependency lock). Still to do: the new device side (paste the code on the phone, and the Android join screen with the device name), a device list with revoke (revoke = a fresh 5-minute code), and the physical test.
- **3g. Physical test**: laptop and S22 pair over Wi-Fi and a capture crosses.

Not reviewed: the owner has accepted that no independent review will be done. Everything above is internally tested only.

## 9. T4 (the sync loop): what exists, what is locked, and the order (2026-11-10)

**Owner decision, 2026-11-10: the update rule is confirmed.** The device with the newer changes sends its events first and the other device applies them. Nothing is ever overwritten or deleted: if the other device had its own different edits, they stay as a separate branch. The owner chose to unlock the real engine (not a separate captures-only exchange).

**What 3g and the link work proved (on a laptop and an S22).** Pairing works, the pairing is saved on both sides, each device lists the other with a key fingerprint, and a real TLS 1.3 connection between the two paired devices works in both directions and checks the other side's key against the signed group (`storage/peer_link.rs`, `commands/link.rs`). No user data crosses that link yet.

**What the sync loop is built from, and why it cannot simply be switched on.** Reading the code showed that the engine is complete in design but every layer is still a gated candidate:

| Piece | State |
|---|---|
| Engine (`sync/engine.rs`) over the `SyncStore` port (`sync_api/ports.rs`) | Built, tested with fakes and in lab qualification. Needs an `AuthenticatedTransport` and a `TrustVerifier`. |
| Store side (`storage/sync_store.rs` `CandidateSyncStore`, `signed_import.rs`) | `CandidateSyncStore::production` returns `ActivationPending` on purpose. Everything else exists, installed by tests. |
| Trust (`sync/trust.rs`) | `RegistryTrust` and `TestTrust` exist only under `cfg(test)` or the Android test feature. Release has only `ClosedTrust`, which refuses everything. A production verifier must be written inside that module (it alone may mint a session). |
| Import ledger tables | `import_candidate.sql`, `import_profile.sql` (G3 create-only policy, bootstrap units, D4 mutable-heads layer) and `signed_profile_candidate.sql`: installed only by tests, **not** in `STEPS`. Several carry notes such as "No activation" and "requires reviewed release". |
| Transport | The TLS socket labs (`tls_socket_lab`, `native_io_lab`, `transport_candidate`) are lab code; the production TLS link is the new `peer_link.rs`, which speaks only a ping. The engine's `AuthenticatedTransport` has no production implementation. |
| Limits | 64-event bootstrap and 256-event signed-origin caps; checkpoint design is a DRAFT. Import speed is unmeasured. |

**First slice: create-only.** The G3 policy creates rows from received events (a capture, an idea, a revision) and never changes or deletes an existing row. That is exactly the thin-path goal ("a capture made on the phone appears on the desktop"), and it is the part that is safe to activate first. Edits that need the D4 mutable layer (changing an existing idea) and the conflict-branch behaviour are the second slice and need their own sign-off.

**Order (each stage ends in something that runs and is tested):**
- **A. Prove the production wiring before freezing schema.** An `AuthenticatedTransport` over the TLS link (`peer_link`), and a production `TrustVerifier` built from the verified registry and the live TLS session. Run the real engine between two real devices in one test process, still on the test-installed import tables. Done when a capture on device A appears on device B with identical fields and replay creates no duplicates (S1, S2).
- **B. Freeze schema v12.** Only after A shows which tables and indexes the loop really needs: one more one-way step for user databases, with the usual pins, an upgrade test from v11 and the Android pins. `CandidateSyncStore::production` stops refusing once v12 is present and the journal is active.
- **C. Commands and UI.** "Sync now" (manual, only while both apps are open), progress and errors, "Last sync". Needs the sync switch ON and at least one paired device.
- **D. Interruption and resume (S6), measurement of import speed, and the physical run on the S22.**
- **E. Second slice** (edits as conflict branches), after the owner signs off the D4 layer; and the checkpoint design before long-lived use.

**Honest size.** This is the largest remaining piece of M05: stage A alone touches the trust module (security-sensitive), a new transport adapter and a two-device integration test, and stage B is a one-way data change. None of it is started.

**Stage A findings (2026-11-10), before any code was kept.**
1. **Wire format is test-only.** `Message`, `Payload` and the types inside them derive `Serialize`/`Deserialize` only under `cfg(test)` (28 gated derives in `sync_api/protocol.rs` and `bootstrap.rs`). A production codec means lifting that gate (it compiles when lifted) and bounding frames; the lab uses 64 KiB records, and a 256 KiB chunk does not fit that as JSON.
2. **No production `AuthenticatedTransport`.** The lab transport (`tls_socket_lab::TlsTransport`) has the right rules to copy: check the network, session, from and to of every message, size limits per payload kind, and an exporter-bound `Binding{hello, exporter}` exchange by both sides before the engine starts. The engine is synchronous and polls `receive()`, so a production adapter needs a pump between the async TLS stream and the engine thread.
3. **Release trust cannot be built yet, because pairing registers no journal origins.** `authorize_binding` and the import ledger require every origin the peer authors to be registered to that device. The pairing grant is issued with `origins: vec![]` (`enrollment_store.rs`), so the signed registry has no link from a device to its journal origin, and the engine would refuse every event as untrusted. A device's journal origin must be carried in the joiner's hello, signed into its grant, and the admin's own origin must be registered too (an extra registry action). That is a change to the pairing ceremony and the signed registry, which are already shipped, tested and paired on real devices.
4. **Profile.** The ledger profile is what the in-process lab proves (two engines over real TLS, captures and projects arrive identical, replay adds nothing). The signed-original profile adds per-event author signatures and the 256-event cap.

So the order becomes: **A0 (new first step): register journal origins in the pairing ceremony and registry**, then the codec and transport adapter, then a production `RegistryTrust` constructor, then the two-device test. Devices paired before A0 would need to be paired again, or get their origins registered by an extra admin action.

**Stage A0 (done, 2026-11-10): journal origins are registered at pairing.** A new signed registry action `Origins` registers journal origins to a member. The admin registers its own origin when it hosts an invitation (`NetworkRegistry::register_admin_origin`, idempotent); the joiner announces its origin in its hello and the admin signs it into the grant (`approve_with_origins`); the joiner checks that the grant holds the origin it announced. Pairing is refused when a device is not keeping its change record (`journal_off`). Checked on the laptop and the S22: both databases hold the same three signed updates and map each device to its own origin. Devices paired before this must be paired again.

**Stage A (done in tests, 2026-11-10): the real engine over the real link.** `runtime/peer_sync.rs` (the layer that may compose storage and sync; `storage` and `sync` may not import each other, which `layering_tests` enforces) runs one sync session over the TLS link of `storage/peer_link.rs`: length-prefixed JSON frames (4 MiB cap), a blocking stream with a 20 ms read timeout so the engine's `receive()` polls, an exporter-bound `Binding` exchange by both sides before the engine starts, and the session trust built by `RegistryTrust::paired` from the signed registry (the membership of both devices and the origins registered to both: a session moves the changes of each). The listener branches on the first frame (ping or sync hello) and runs the session on a blocking thread; the store comes from a factory, and production's `CandidateSyncStore::production` still refuses with `ActivationPending`. The message encoding (`Serialize`/`Deserialize` on the protocol types) is no longer test-only. Test (`storage/journal/peer_sync_tests.rs`): two paired devices with real keys; a project and a capture made on A appear on B identical; the same session again adds nothing; a capture made on B reaches A; a device outside the group gets no sync. The import tables are still the test-installed ones, so this is not yet reachable from the app. A session ends when both sides have said they are idle: a control frame (`ARTHUR-IDLE1`, not JSON, never seen by the engine) is sent after five quiet polls and withdrawn by any later message, so neither side stops while the other still has something to send. A session cut short (a dropped link, the 5-minute cap) is simply run again.

**Known issues carried forward.** (1) A grant expires one hour after it is signed, counted on the app's monotonic clock; a paired device would stop being trusted after about an hour of the app running. (2) `grant_test_origins` assumes epoch 1; the real group is at epoch 3 or more, so the production path must record permissions at the real epoch. (3) Devices keep their paired state in separate import ledgers that stage B has to create and fill at pairing.

**Next: stage B** (schema step 12 with the import ledger, filled from the signed group at pairing, and `CandidateSyncStore::production` allowed once it exists), then C (the Sync now button).

**Stage B (done in tests, 2026-11-10): schema step 12 and the real store.** `storage/m05_v12.sql` adds the import ledger as tables only (21 tables, 31 triggers: the candidate ledger of `import_candidate.sql` plus the G3 create-only policy, bootstrap evidence and the dormant head layer of `import_profile.sql`; the one fixed `import_g3_policy` row is the only data). `STEPS` is 12 and `SCHEMA_VERSION` is 12. A v10 database upgrades to 12 keeping every row, and the future-version test now uses 13. The old test installers still work: they skip the SQL when the tables already exist, and the legacy import-ledger fixtures (`storage_tests::upgrade`) now migrate only to step 11 so they keep starting without the ledger. `CandidateSyncStore::production` no longer always refuses: it opens once the ledger, the G3 policy and the journal exist. `sync_store::align_with_group` fills the ledger from the signed group before each session (this device and the group's network; each other enabled member at the current epoch; the journal origins registered to this device and to each member; a member that left is disabled, never deleted; a ledger bound to another device or group is refused, never rebound). The two-device test no longer installs anything by hand: it runs the production store and trust over the real link and passes. Not yet done: the Android pins moved to 12 but the on-device run has not been repeated, and the D4 mutable-head tables exist but nothing writes them until its policy is signed off.

**Stage C (done, 2026-11-10): Sync now.** `commands/sync_run.rs`: `start_sync(fingerprint)`, `get_sync_run`, `clear_sync_run`. A click dials the paired device at its last known address (`storage/peer_link::sync_with`) on its own thread with `CandidateSyncStore::production`; the screen polls once a second. The result says how many new items arrived here and how many were offered to the other device (`import_events` and `import_sent` counts before and after), and whether anything needs attention. Failures say why: sync off, not paired, no address, unreachable, not trusted, too large (press again), other. `SyncStatus.lastSyncAt` is the latest finish recorded in `peers.json` (also recorded by the listener when another device syncs in). Settings > Sync shows a **Sync now** button next to **Test connection** for each other device; once a device is paired the copy says sync is manual. **Checked on a laptop and an S22:** the laptop sent 6 items and the phone recorded all 6 as applied (`import_sent`, receipts); a second press says nothing is new. Not yet checked on the devices: the phone-to-laptop direction.

**Refresh (2026-11-10).** `ProjectsState.reloadAll` re-reads the project list and bumps `dataVersion`, which captures, ideas, connections and review already depend on. A **Refresh** button is in the desktop sidebar (above Settings) and in the phone header (beside Settings); it only reads this device again. A sync that finished with a result also reloads the screens by itself. Items that another device syncs INTO this one while its app is open still need a Refresh (or a screen change): there is no push from the listener to the screen yet.

**Grant expiry (fixed, 2026-11-10).** A grant no longer expires (`i64::MAX`, like the admin); a paired device stays trusted until it is revoked. The old grant expired one hour after it was signed, counted on the app's own clock, which restarts with the app. Devices paired before this fix keep the old grant (immutable signed history) and must be paired again to get it.

