# M05 Scale and Incarnation Findings (read-only investigation)

Date: 2026-11-06. Method: reading the code and the existing tests on branch `cleanup/m05-remove-g4-physical-admission`. No production behavior was measured; numbers below are the constants and checks in the source. Treat the conclusions as strong leads to confirm with a measurement, not as benchmarks.

## Summary

The sync stack is correct and well-tested inside its qualification bounds, but those bounds are tiny and one of them is crossed by normal use:

1. **A device can never bootstrap a new device once it has more than 64 journal events.** Normal use creates one event per write.
2. **Signed incremental sync stops at 256 events per origin incarnation,** and nothing prunes older events.
3. **Every app launch that activates the journal mints a new incarnation and restarts the sequence at 1.** Peers accept only one incarnation per origin, so a device's events after its first restart are not accepted.

Items 1 and 2 are scale ceilings. Item 3 is a correctness gap that affects even a single user with two devices on day two. It needs an owner decision before schema v10 activation.

## 1. The ceilings (with sources)

| Limit | Value | Where | Effect |
|---|---|---|---|
| Events in one snapshot | 64 (`BOOTSTRAP_EVENTS`) | `sync_api/bootstrap.rs`; enforced in `storage/bootstrap_store.rs` capture loop (`LIMIT 65`, then `SnapshotTooLarge`) | The snapshot is built from **every** row of `sync_bundles` plus `import_events`. The 65th event makes capture fail. |
| Rows in one snapshot | 2,048 (`BOOTSTRAP_ROWS`) | `sync_api/bootstrap.rs` | Caps materialized state. |
| Snapshot image | 4 MiB (raw cores at most half of that) | `BOOTSTRAP_BYTES` | Caps total history size. |
| Retained events per origin incarnation | 256 (`MAX_EVENTS`) | `sync_api/protocol.rs`; `e2_origin_seals.seq` and `e2_baselines.seq` `CHECK(seq BETWEEN 1 AND 256)`; `retain_validated` rejects `id.seq > MAX_EVENTS` | The 257th signed event from a device is `unsupported`. |
| Pending unsigned signatures | 256 | `e2_pending_signatures` check in `signed_import.rs` | |
| Logical quotas (candidate) | 256 MiB payload, 64 MiB metadata | `Limits::candidate()` in `journal/storage.rs` | Reasonable for a phone, but not the binding limit. |

How events accrue: one `create_capture` is one journal write and one `sync_bundles` row (`storage_tests::k03`), and the same holds for edits, relations and project changes. The existing 2,047-capture test only passes because the fixture packs about 32 captures into each event (`f::capture_batches(s, 2047, 32)`); the app does not batch like that.

`sync_bundles` is append-only and immutable, and there is no compaction. Foreign events stay in `import_events` as retained originals.

## 2. Incarnation rotation on every activation

`journal/stream.rs::initialize` seals the previous active incarnation and inserts a **new** one (`Uuid::new_v4()`), with `bootstrap_required=1`, every time the journal is activated. The readiness report states this as intended ("every new owner receives a fresh incarnation"), and `storage_tests::k02` asserts it. The reasoning was rollback safety: a restored older database must not continue an old sequence.

The consequence for sync:
- The signed importer accepts one incarnation per origin (`e2_origin_seals.origin` is the primary key and `incarnation` is `UNIQUE`). A second incarnation hits `prefix.incarnation != id.incarnation` and is quarantined as `UnsupportedImportPolicy` (tests `r8_s08…`, `e2_17…`).
- Therefore after the device that produced events restarts the app (or reactivates the journal for any reason), its next events are not accepted by its peers. Nothing in the app is wired to the journal yet, so this has not shown up in product behavior.
- The owner's v1 decision ("restore or key loss means re-pair") is not enough on its own: a normal launch has the same effect.

Related bug in my own baseline code (to be fixed next): `seal_baselines` in `signed_import.rs` looks up an existing seal by origin only. If a peer sends a snapshot with a **different incarnation** for an origin that already has a seal, it must be refused, but the code can silently `continue`. A refusal test will be added.

## Decision and implementation status (2026-11-06)

**Incarnation policy decided: rotate only when a rollback is suspected (option A).** Implemented at the journal level:
- `journal/anchor.rs` stores the last committed (incarnation, sequence, hash) in a checksummed file in the owned data root, outside the database.
- `JournalKernel::activate_persistent` keeps the active incarnation and continues the sequence only when the database still contains the anchored tip. A missing, damaged, wrong-incarnation, wrong-hash or ahead-of-database anchor rotates, as before. An anchor that lags the database (crash between COMMIT and the anchor write) is safe and continues.
- The existing `activate` is unchanged and still rotates every time (K02 contract); production composition will call the persistent path.
- Tests: `anchor_policy_tests.rs` a01 to a05 and the anchor unit test; two mutations were checked.
- **Not claimed:** a restore of the database AND the anchor together (a whole-disk image restore) is not detectable without an external monotonic counter. Android auto-backup is already excluded for app data, which narrows the practical case. **Not done:** wiring `activate_persistent` into the owner startup (part of schema v10 activation), and re-pairing UX after a rotation.

## 3. Options (each needs owner approval; they touch frozen journal semantics)

### Incarnation policy
- **A (recommended): rotate only on suspected rollback, not on every launch.** Persist the journal tip (sequence and hash) in an OS-protected location (CNG or Keystore backed, next to the existing device identity) and compare it on activation. Same tip means keep the incarnation. A lower or different tip means rotate and require a fresh bootstrap or re-pair. This matches the stated purpose of rotation and removes the day-two failure.
- **B: accept multiple incarnations per origin.** This is the R9 groundwork that was removed. It needs a signed rotation action, an anti-rollback fence and registry changes. It is heavier and was the original blocker.

### Scale
- **A (recommended): checkpointed state sync.** Build a snapshot from current rows plus a checkpoint (origin, incarnation, high-water sequence and hash), paginated across several bounded units, not from the whole event log. After a checkpoint is acknowledged by all paired devices, older event cores may be compacted away. Replace the lifetime `MAX_EVENTS` cap with a cap on in-flight, unacknowledged events. The baseline seal already acts as the checkpoint on the receiver side.
- **B: raise constants.** Not safe on its own: the R9 stress runs show 64 events and 2,048 rows already take several seconds of single-threaded work under the 5-second per-event budget. Raising the caps without pagination would just move the failure.

## 4. Recommended order

1. Owner decision on the incarnation policy (A above). Without it, schema v10 activation would ship a sync that works exactly once per launch cycle.
2. Fix the baseline incarnation check and add its test (small, mine).
3. Design note for checkpointed snapshots and retention (pagination, in-flight window, compaction rules, what must stay for conflict and audit evidence). Review with the owner before touching the importer.
4. Only then consolidate SQL into the v10 migration, because items 1 and 3 change the tables.

## 5. What I did not verify

- No timing or memory measurements on a phone.
- Whether any caller already avoids the per-launch rotation in a way I missed. The tests and the readiness report both say it rotates.
- How the Android lifecycle (process death, backup restore) interacts with the rollback-detection idea.
