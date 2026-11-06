# M05 Scale Measurements (2026-11-06)

Companion to `m05-checkpoint-scale-design-DRAFT.md` and `m05-scale-and-incarnation-findings.md`.

## Method and limits

- Harness: ignored tests in `storage/journal/scale_bench.rs` and `storage/sync_mvp_tests.rs`. Run with `cargo test --release --lib scale_ -- --ignored --nocapture --test-threads=1`. They print numbers and assert nothing about speed.
- Machine: one Windows 11 desktop, NTFS, SQLite `synchronous=FULL`, synthetic data, release profile unless noted. Android and a phone were NOT measured. Phones will be slower; treat these as a lower bound.
- Noise: the same benchmark gave a journaled-write median of 37 ms in one run and 20 ms in another (disk and background load). Use the scaling shapes, not single figures. Two release runs and one debug run are summarised; ranges are shown where they differ.
- The import measurement uses the in-memory fake transport with no TLS and no signatures, so it understates a real signed exchange.

## 1. Event sizes (800 synthetic sessions, 2,099 events)

| Event kind | Count | Average | Median | 95th pct | Largest | Rows touched |
|---|---|---|---|---|---|---|
| Capture (mostly short, some 1.5k and 20k characters) | 800 | 2.7 KB | 0.97 KB | 3.1 KB | 28 KB | 1 |
| Distillation, 2 objects | 800 | 4.5 KB | 4.5 KB | 4.6 KB | 4.7 KB | 9 |
| Edit (new revision) | 267 | 4.2 KB | 4.2 KB | 4.3 KB | 4.4 KB | 3 |
| Relation | 200 | 1.5 KB | 1.5 KB | 1.5 KB | 1.5 KB | 1 |
| Project | 32 | 0.76 KB | 0.76 KB | 0.76 KB | 0.76 KB | 1 |

- Roughly 3.4 KB of canonical event per event on average. The whole database was 17.4 MB for 2,099 events, about 8.3 KB per event; the canonical bodies are only about 41% of the file, the rest being effects, indexes and the domain rows themselves.
- A realistic "session" here produced about 2.6 journal events (capture, distillation, sometimes an edit, relation or project). So 64 events is roughly 25 sessions and 256 events roughly 100 sessions.

## 2. Write cost

| Case | Median | 95th pct |
|---|---|---|
| Journaled write, any kind | 20–37 ms | 33–60 ms |
| Plain v9 capture write, no journal (control) | 8 ms | 15–24 ms |
| Plain v9 database growth | about 1 KB per capture | |
| Journal database growth, short captures | 2.6–4.4 KB per event | |

The journal costs roughly 2.5 to 5 times a plain write in time and 2.5 to 4 times in space. A single write is still tens of milliseconds, which is acceptable for a person typing; the problem is how it grows (section 3).

## 3. Cost versus log length (short captures, one incarnation)

| Events in log | Write rate | Activation (kept incarnation) | Database | Quota check (run on every write) |
|---|---|---|---|---|
| 250 | 47–115 /s | 36–61 ms | 1.1 MB | 2.4 ms |
| 1,000 | 41–105 /s | 108–190 ms | 2.9 MB | 2.1 ms |
| 4,000 | 24–44 /s | 0.5 s | 10 MB | 11.6 ms |
| 16,000 | 12–13 /s | 4.4–5.2 s | 39 MB | 50 ms |

- **The quota check is linear in the log**: about 3 microseconds per event, so 50 ms at 16,000. It runs on every write (and again when the bundle is finalised), which explains most of the drop in write rate. This is a confirmed O(N) cost, and it is cheap to fix (keep running totals instead of summing the table).
- **Activation grows faster than linearly** (4,000 to 16,000 events is 4 times the events but about 10 times the time). At 16,000 events a desktop needs 4 to 5 seconds before the first write; a phone would need considerably more. This is the full-log scan in `recover_history`.
- The database stays near 2.6 KB per event for short captures once the fixed overhead is amortised.

## 4. Signature cost

One ECDSA P-256 verification took 35–46 microseconds. Re-verifying every stored original on each read of the prefix would take about 9 ms for 256 originals and about 3.5 to 4.6 seconds for 100,000, signatures only. At today's 256 cap this is small. The SQL loading and decoding around each original is not included and was not measured, so signature verification is a minor term and the real `prefix()` cost is unknown.

## 5. Import of received events (fake transport)

| Events received | Total | Per event | Import quota check |
|---|---|---|---|
| 16 | 0.65–0.71 s | 41–44 ms | 0.8 ms |
| 64 | 3.0–3.5 s | 46–55 ms | 0.8 ms |
| 128 | 6.8–8.9 s | 53–69 ms | 1.0 ms |
| 250 | 12.8–17.1 s | 51–69 ms | 1.0 ms |

- Receiving 250 events takes 13 to 17 seconds even without TLS. Per-event cost rises a little with count. The quota check is not the cause (about 1 ms).
- **Where the 40–70 ms per event goes is not known.** Candidates are the per-event authorization and registry checks, the materialization of rows under the frozen observers, and per-event commits with `synchronous=FULL`. This needs a profile before any design relies on a number. At about 50 ms per event, a second device with 5,000 captures would need over four minutes of import, so import speed matters for rebootstrap.

## 6. What this changes in the design

1. The checkpoint design stands, and the numbers support its first step: persisted derived state fixes the activation cost, and replacing the per-write table scan with running totals fixes the write-rate decay. Both are independent of the larger schema change and low risk.
2. A cheap fix for the quota scan can ship first, behind the existing journal tests, without waiting for the schema decision.
3. Unit sizing for paginated snapshots cannot be chosen yet. A unit of 64 events costs several seconds to apply on a desktop, and the cost per event is unexplained. Profile the import path first.
4. The retention window and rolling-baseline interval remain open. Signature cost does not constrain them at the sizes considered; storage and import time do.
5. An approximate budget for "a normal heavy user" (not yet agreed): a few thousand sessions a year is on the order of 10,000 events a year, so the 16,000-event row is about the one-year point. Activation and write cost at that size are the real v1 targets.

## 7. Next measurements

- Profile the import path (per-event time split by authorization, materialization, commit).
- Measure `prefix()` end to end with a real signed registry at 256 originals.
- Repeat A, B and C on the Android emulator and a physical ARM64 phone.
- Record peak memory during activation at 16,000 events.

## 8. After the first two fixes (same machine, release build, later the same day)

Two low-risk changes were made and re-measured:

1. **Quota totals** (`sync_quota`, trigger-maintained): the per-write quota check is flat at 0.1 to 0.3 ms from 250 to 16,000 events (it was 2.4 ms and 50 ms). Write rate at 16,000 events went from 12 per second to about 72 per second.
2. **Running cache-byte counter** in the in-memory history (the memory bound used to re-walk the whole cache after every event during recovery, on every write, and once per legacy row): activation at 16,000 events went from 3.6 to 5.2 seconds to about 1.5 seconds, and the scan is now linear (4,000 to 16,000 events costs about 3.2 times as much, was about 10 times).

| Events | Write rate | Activation | of which the bundle scan | Quota check |
|---|---|---|---|---|
| 250 | 74 to 146 per s | 30 to 70 ms | 18 to 50 ms | 0.1 to 0.3 ms |
| 1,000 | 86 to 105 per s | 95 to 125 ms | 77 to 88 ms | 0.1 ms |
| 4,000 | 101 to 104 per s | 460 to 580 ms | 350 to 600 ms | 0.2 ms |
| 16,000 | 72 to 73 per s | 1.5 s | 1.1 s | 0.1 ms |

Run-to-run noise is about 2 times; the shapes are what to trust. Activation is still linear (about 0.1 ms per event), of which roughly 0.4 s at 16,000 is the live-row audit and the rest is the bundle scan.

### A second, independent ceiling: the in-memory derived cache

The kernel keeps every creation reference, removal and facet head in memory, bounded by a 64 MiB budget (`Limits.metadata`) at roughly 1 KiB plus key bytes per entry. Measured on a mixed history (600 captures, 300 objects): **about 4.2 KB of budget per domain row** (captures, objects and revisions), so the budget is exhausted at about **15,800 domain rows**. Beyond that, activation and writes fail with a metadata-quota error regardless of how many events exist. A heavy user can reach this within about a year (for example 6,000 captures, 3,000 objects and 6,000 revisions). Fixing event scan time alone does not remove it.

What this changes: "persisted derived state" has to mean looking up creation references, removals and heads from the database (SQL point lookups, as `stored_head` already does for heads) instead of caching them all in RAM, and giving the reducer a lookup interface instead of a map. That is a larger refactor than a counter and touches the reducer inputs; it should come before the larger schema work because it removes the ceiling that the schema work would otherwise inherit.

## 9. Database-backed history (the in-memory ceiling is removed)

The kernel no longer caches local creations, removals or facet heads in memory. Lookups read `sync_records`, `sync_removed` and `sync_entity_heads`; only the import-bounded foreign history stays in RAM. Activation streams the log once, derives the same facts into connection temp tables and requires them to equal the persisted tables, so it is as strict as before (seven tampering cases are refused in tests).

### Ceiling proof (release build, one machine, 40,000 captures and 20,000 objects)

| Domain rows | Records | Heads | Bundles | Database | Activation |
|---|---|---|---|---|---|
| 20,000 | 30,000 | 50,000 | 15,000 | 63 MB | 3.4 s |
| 40,000 | 60,000 | 100,000 | 30,000 | 126 MB | 7.5 s |
| 80,000 | 120,000 | 200,000 | 60,000 | 253 MB | 16.5 s |

The old cache failed near 15,800 domain rows; activation now succeeds at 80,000 (five times that) with a log of 60,000 events. Process memory was not measured, so the claim is "the budget check that caused the ceiling no longer exists and activation succeeds at five times the old limit", not a memory figure.

### Costs of the change

| Events in the log | Write rate before | Write rate now | Activation before | Activation now |
|---|---|---|---|---|
| 4,000 | about 100 per s | about 155 per s | 0.46 s | 0.41 s |
| 16,000 | about 72 per s | about 91 per s | 1.5 s | 3.0 s |

Writes are faster (no cache work). Activation is about twice as slow at 16,000 events because the per-row audit now makes database point queries (about 1.5 s of the 3.0 s) and the log scan writes to temp tables (about 1.5 s). Cached prepared statements did not change this. Activation cost is linear at about 200 microseconds per domain row, so a desktop with 100,000 rows would need about 20 seconds at every launch, and a phone more.

### What this means

Re-verifying the whole log and every row at each launch cannot scale, with any implementation. The remaining step is verify-only-what-changed (a trusted verified tip, with a full verification on demand and after any restore or rollback). It trades startup detection of corruption in old, already-verified history for scalable startup, so it is a policy decision for the owner. Full verification remains the default until that is decided.
