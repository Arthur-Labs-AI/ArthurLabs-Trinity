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
