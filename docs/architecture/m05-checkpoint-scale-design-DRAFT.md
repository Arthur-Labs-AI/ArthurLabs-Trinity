# M05 Checkpointed State Sync and Retention — DRAFT FOR OWNER REVIEW

Status: proposal, 2026-11-06. Nothing here is implemented. It answers the scale findings in `m05-scale-and-incarnation-findings.md` (the incarnation half is decided and built; this is the scale half). It proposes changes to the dormant v10 journal and import schema, which the owner treated as frozen, so it needs explicit approval. Because v10 has never shipped, now is the cheapest time to change it.

Update 2026-11-06: the measurements this draft asked for have been run for the local journal and the unsigned import path; see `m05-scale-measurements.md` (key results: per-write quota scan is linear in the log, activation reaches 4 to 5 seconds at 16,000 events, import costs about 50 ms per received event for reasons not yet profiled). The owner approved changing the unshipped v10 schema.

Method and honesty: the structure below was derived from reading the code and the contract; numbers marked as constants are source constants, and measured figures live in the measurements report. Numbers I quote are constants in the source, not measurements. Section 8 starts with the measurements that must come first, and several parameters stay undecided until then.

## 1. The problem, in code terms

| Constant | Where | What it really bounds today |
|---|---|---|
| `BOOTSTRAP_EVENTS = 64` | `sync_api/bootstrap.rs`, enforced in `bootstrap_store.rs` capture | The snapshot contains **every** journal event and every retained import, so it fails with `SnapshotTooLarge` at the 65th. |
| `MAX_EVENTS = 256` | `sync_api/protocol.rs`; `quota()` in `sync_store.rs` (`import_events` count); `CHECK(seq BETWEEN 1 AND 256)` on `e2_origin_seals` and `e2_baselines`; `retain_validated` | The receiver may hold at most 256 received events for the whole life of a database, and a signed origin can reach sequence 256 and no further. |
| 64 MiB logical evidence, 65,536 heads/creations, 8 members | `quota()` | Reasonable ceilings for a phone; not the binding limit. |
| `prefix()` re-verifies every stored original signature each time it is read | `signed_import.rs` | Cost grows linearly with the number of retained originals; fine at 256, unusable at tens of thousands. |
| `recover_history` scans every `sync_bundles` row at each activation | `journal/stream.rs` | Activation cost grows with the whole event log. |

The contract (`m05-sync-contract.md`, sections 6 and 8) never intended "64" or "256" as lifetime caps: 64 events was a **batch** size, and it already says to prune journal payloads once peers have committed them or an authenticated snapshot covers them, never pruning domain history, conflict evidence, revocation high-water or the hash checkpoints. The code hard-coded batch and qualification sizes as lifetime limits, and `import_events` and `sync_bundles` carry "retained" delete triggers, so nothing is ever compacted.

One capture is one journal event, so the practical ceiling today is about 64 writes to bootstrap a second device and about 256 signed events per device before sync refuses.

## 2. What must not change (invariants)

1. The domain tables stay authoritative; the log is transport and provenance. Revision bodies and the revision DAG are append-only, a user relation is never overwritten by a model relation, and concurrent heads keep both branches.
2. No applied ACK before a durable commit; uncertain COMMIT is reconciled by event identity.
3. Authorization (registry, revocation, origin scope) is rechecked before work and immediately before COMMIT.
4. Conflict evidence, collisions and unsupported material are retained, not compacted.
5. Origin hash chains stay verifiable from a checkpoint, so a fork or truncation is still detected.
6. Every transaction has a bounded amount of work, so a phone can finish it inside the existing deadlines.
7. Pairing, revocation and the incarnation anchor (already built) are unaffected.

## 3. Proposal in one paragraph

Separate three things the code fuses: the **domain rows** (authoritative state), the **replication log** (event bodies, needed only until peers have them), and the **checkpoint** (per origin and incarnation: the last sequence and hash, plus the persisted facts later events depend on). Bootstrap sends state plus checkpoints, in bounded, dependency-ordered units, not the whole log. After a checkpoint is acknowledged, old event bodies are compacted to small stubs. Counts and sizes are then bounded by what is in flight, not by lifetime.

## 4. Components

### 4.1 Persisted derived state (DONE 2026-11-06: database-backed history; see `m05-scale-measurements.md` section 9)

Measured update (see `m05-scale-measurements.md` section 8): the per-write quota scan and the quadratic memory-bound check are already fixed with exact running totals. What remains is the cache itself: it costs about 4.2 KB per domain row against a 64 MiB budget, a hard ceiling near 15,800 rows. So this step must replace the RAM maps with database lookups (and give the reducer a lookup interface), not only persist them for faster startup.


Today the kernel rebuilds in memory, at every activation, the facts later events need: creation references per row, the removed set, facet heads, and the legacy baseline hashes. Heads are already a table (`sync_entity_heads`, described in the SQL as derived from the bundles, with a foreign key to them); creation references and removals are not. Add `sync_records` (entity, key, creating event reference) and `sync_removed`, written by the same finalizer that writes the bundle, plus a `sync_checkpoint` row per origin and incarnation. Activation then loads these tables and replays only bundles after the checkpoint, so activation cost stops depending on the length of the log. A differential test asserts that the rebuilt-from-log state equals the persisted state for the same database.

### 4.2 Checkpoints

A checkpoint is `(origin, incarnation, seq, hash)` plus the id of the state it was cut with. On the receiver side the existing `e2_baselines` row is already this. On the sender side a checkpoint is written when every enrolled peer has acknowledged up to `seq` (applied cursors already exist in `import_delivery`/`import_progress`), or when policy marks an absent peer `needs_rebootstrap` (section 4.5).

### 4.3 Paginated snapshot units (replaces the single 64-event image)

A snapshot becomes a manifest of ordered units. Each unit stays within today's proven per-unit caps (64 events, 2,048 rows, 4 MiB, 256 KiB chunks) so the existing capture, staging, hash-binding and tamper tests still apply per unit. Units are ordered by dependency (projects and captures, then objects and revisions with evidence, then relations, then claims and proposals) and every unit is closure-complete: it contains everything its rows reference, or references only rows from earlier units. The manifest binds unit hashes, the checkpoint vector and the network. The receiver publishes unit by unit, each in one owner transaction with a durable progress cursor, so a crash resumes at the next unit and a lost ACK is a no-op.

Open design point (owner decision, section 7): the contract says not to expose half of an object's DAG. A parent-closed prefix of an immutable DAG is itself a valid DAG, so units can be visible as they land, with the object's current-revision pointer set only by the unit that carries its head. The alternative is to stage all units invisibly and publish once, which restores all-or-nothing visibility but puts back a size ceiling (the staging budget).

### 4.4 Compaction of event bodies

Once a checkpoint covers events up to `seq`, their bodies may be replaced by stubs `(event, origin, incarnation, seq, hash, previous hash)`, which keep the hash chain verifiable. Never compacted: events with `conflict`, `deferred`, `unsupported` or `rejected` outcomes, collision evidence, anything inside the unacknowledged window, and the revocation high-water. Today `sync_bundles` is guarded by an "immutable" trigger and `import_events`, `import_conflicts` and `import_collisions` by "retained" delete triggers; compaction needs one guarded path (the maintenance writer, in one transaction) and the triggers must allow only that path. **Compaction must blank the body in place, not delete the row**: `sync_entity_heads.event_id` has a foreign key to `sync_bundles(event_id)` (and other tables reference `import_events`), so the row stays and `canonical_bytes` / `bytes` become nullable behind a `compacted` flag with a CHECK that a compacted row keeps its hash, previous hash and sequence. This is the schema decision that is cheapest before activation.

### 4.5 Retention policy for absent peers

An enrolled device that never returns must not force unlimited retention. Proposal: bodies are kept until all enrolled peers acknowledge, or until a configurable limit (days and bytes) passes, whichever comes first; after that the peer is marked `needs_rebootstrap` (as the contract already says) and the user sees it. Rebootstrap uses 4.3, so it costs bandwidth, not data. The numbers are an owner decision after measurement.

### 4.6 Rolling baselines on the receiver

The receiver verifies each author signature when it admits an event and then seals the accepted prefix with its own OS key. Re-seal a new baseline every K accepted events (K to be chosen, for example 128) and stop re-verifying older originals in `prefix()`. This bounds read cost to the events since the last baseline. It also lets the schema check on sequence widen from 256 to the full 64-bit range. Author-signature evidence for old events then lives only in the archive or is dropped; forwarding another device's old events is out of v1 scope, so nothing needs it.

### 4.7 Quotas

Replace "events ever received" with "bodies currently retained" plus a bytes budget, and keep the 64 MiB logical evidence and 65,536-head ceilings until measurement says otherwise. The number of enrolled members stays at 8.

## 5. Failure behavior

| Case | Required result |
|---|---|
| Crash between unit publication and its cursor | Unit publication and cursor commit together; resume at the next unit |
| Lost ACK for a unit or checkpoint | Idempotent re-send; exact bytes compared |
| Compaction crash | Stub and body removal commit together; otherwise nothing changed |
| Peer returns after its range was compacted | It is marked `needs_rebootstrap`, never served a gap or a partial log |
| Checkpoint disagrees with a peer's chain | Treat as a fork: retain evidence, stop, show attention |
| Disk full during compaction or a unit | Transaction rolls back; storage-full status |

## 6. Test strategy

- **Differential**: for generated histories (captures, edits, branches, merges, relations, claims), state after compaction and after unit-by-unit bootstrap equals state from the full-log path, row for row.
- **Scale**: synthetic 1k, 10k and 100k event histories; assert bounded memory and time per transaction, bounded activation time, and bootstrap resumes after a kill at every unit boundary.
- **Crash injection** at every commit point already supported by the fault tests (deferred FK commit failure, storage full, rollback failure).
- **Adversarial**: tampered unit, reordered units, a manifest missing a unit, a checkpoint that does not match the chain, a stale peer.
- Existing suites (journal, import, baseline, anchor, signed) keep running unchanged against the per-unit path.

## 7. Decisions needed from the owner

1. Approve changing the frozen v10 journal and import schema (persisted records and removals, checkpoint rows, nullable bodies or stubs, reworded retention triggers). Recommended: yes, before activation.
2. Visibility during bootstrap: progressive, parent-closed units with an "importing history" status (recommended) or all-or-nothing staging with a size ceiling.
3. Retention for absent peers: days and bytes before `needs_rebootstrap` (after measurement).
4. Whether old author-signature envelopes are archived or dropped after a rolling baseline (recommended: dropped; forwarding is out of v1).

## 8. Order of work

1. **Measure** (read-only plus a benchmark harness): bytes per typical capture, edit and relation event; rows per event; time to apply an event and to bootstrap N events on this machine, then on the Android emulator and a real phone. Without this, K, the retention window and the unit caps are guesses.
2. Persisted derived state and checkpoint tip (4.1). No visible behavior change; unlocks everything and fixes activation cost.
3. Paginated units (4.3) behind the existing bootstrap tests.
4. Compaction (4.4, 4.5) and rolling baselines (4.6); lift the 256 caps.
5. Fold the final tables into the single schema v10 migration.

## 9. Not covered

Cross-device conflict resolution UX, the pairing flow, discovery, background scheduling and the app surface are separate work. Compaction does not change how conflicts are shown or resolved.
