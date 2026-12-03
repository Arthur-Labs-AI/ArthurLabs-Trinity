# M05 Home Node Sync — Current State (English summary)

As of 2026-11-06, branch `cleanup/m05-remove-g4-physical-admission` (based on `feature/nodes-integration` at `0635146`).
This replaces the original Phase 0 handoff (dated 2026-10-09) as the starting point. It does not replace the detailed engineering reports, which stay as history.

## 1. Where things stand

The Phase 0 handoff said M05 was not implemented. That is no longer true. A large native sync stack exists, but it is **dormant**: nothing in the running app calls it.

| Handoff phase | State |
|---|---|
| P0 contract and threat model | `m05-sync-contract.md` exists. A smaller v1 scope is proposed in `m05-v1-minimal-contract-DRAFT.md` (needs owner review). |
| P1 durable change feed | Implemented in `storage/journal/` (journal kernel, snapshots, quotas). Tested on a synthetic v10 schema only. |
| P2 idempotent receiver | Implemented for original Project/Capture, history, and signed originals. Some mutable cases are intentionally unsupported. |
| P3 pairing and transport | Pinned mutual TLS 1.3 with Windows CNG and Android Keystore keys works in tests. **Production pairing is closed** (`N1_AUDIT_PENDING`). |
| P4 status, recovery, UI | Not started. No `ArthurClient` sync surface and no UI. |

Production is still **schema v9**. The v10 journal tables, import ledgers and enrollment tables are test-installed SQL, not migrations.

## 2. Verified on this machine (2026-11-06)

- Native Rust suite: 1503 passed on `0635146`. After the G4 removal and the `CommittedCleanupFailed` removal, the full suite gives **1448 passed, 0 failed, 25 ignored** (541 s, `--test-threads=1`). About 55 tests were removed with the G4 suites.
- `npm run typecheck`, architecture tests (88/88), frontend (561/561 plus build), `cargo fmt --check` and clippy (`-D clippy::all`) pass.
- Not re-run here: Android emulator and device runs, isolation scripts, hosted CI. Those still rest on the earlier engineering reports.

## 3. Cleanup done so far

1. Dependency map written: `m05-cleanup-dependency-map.md`.
2. **G4 physical admission removed** (commit `c242bf8`): the owned test VFS, capacity providers, admission sessions and per-operation declarations, plus their test suites. The kernel keeps logical quotas, `SQLITE_FULL` classification and rollback/commit-uncertainty handling. `storage_fault_tests` and `fault_io` were kept because they never depended on it.
3. `Error::CommittedCleanupFailed` removed (it became unreachable).
4. **Trusted-baseline snapshot implemented** in the signed-original profile (commit `7e13ed7`): a TLS-authenticated unsigned snapshot, sealed locally at its high-water mark (`e2_baselines`), extended by ordinary signed events. Tests: `signed_baseline_tests.rs`.
5. **R9 removed**: signed snapshot sidecar and tables, protocol version 3 (`m05-signed-history-candidate-v1`), the five `SignedSnapshot*` payloads, `signed_bootstrap.rs`, `signed_history_tests.rs`, the multi-incarnation accepted-prefix representation (`r9_*`), the E2-to-R9 upgrade code, the cross-device harness mode `signed-history` (scenario 50) and the `-SignedHistory` switch of `verify-cross-device.ps1`. One accepted representation remains (`e2_origin_seals`, `e2_originals`, plus `e2_baselines`). The host-only Android check count is now 33.

6. **Incarnation policy implemented at journal level** (rotate only on suspected rollback, via an external tip anchor): `journal/anchor.rs`, `activate_persistent`, `anchor_policy_tests.rs`. Production wiring is part of schema v10 activation.

7. **Pairing: QR mode only, implemented behind the dormant gates.** `m05-pairing-design-DRAFT.md` (design, awaiting external review). Code: `sync/security/possession.rs` (HKDF-SHA256 key from a 128-bit secret, HMAC proofs over the channel-binding digest, built on `ring`), `pairing_qr.rs` (strict, checksummed `ARTHUR1:` invitation codec), `PairingSecret` replacing the six-digit code, and `security_pairing_tests.rs` (the same durable ledger behaviours as before, now driven by the possession proof). The PAKE lab, RFC 9807 vectors, `opaque-ke`/`rand`/`argon2` dependencies, the qualification advisory files, `verify-dependencies/isolation` scripts and the CI isolation step are removed (`crypto-bigint` and ~25 packages left the lock). Live pairing, listener and dialer remain closed (`N1_AUDIT_PENDING`, now meaning: pending independent review of the pairing design). Not done: issuer-side QR rendering, Android camera scanning, the pairing screens, the live endpoint.

8. **Scale design drafted** for owner review: `m05-checkpoint-scale-design-DRAFT.md` (persisted derived state and checkpoints, paginated snapshot units, in-place compaction, rolling baselines). Nothing implemented; it proposes changing the not-yet-shipped v10 schema and starts with measurements.

9. **Scale measured** (local journal and unsigned import, release build, one Windows machine): `m05-scale-measurements.md`. Owner approved changing the unshipped v10 schema for the checkpoint design.

10. **In-memory ceiling removed** (commit `67a3061`): journal history is database-backed (`sync_records`, `sync_removed`), activation derives and compares into temp tables, quota and memory-bound checks are O(1). Activation succeeded at 80,000 domain rows (old ceiling about 15,800). Activation is now about 200 microseconds per row and still full-verification; the remaining scale step is trusted-tip (suffix) verification, which needs an owner decision.

11. **Simplification inventory written** (read-only): `m05-simplification-inventory.md`. Verified-unused candidates: local snapshot v2 (about 2,450 lines with tests), expiry executor (about 1,150), R9 diagnostics leftover; the LAN route layer (about 2,400) is a likely deferral pending a dependency trace. Removals executed 2026-11-07, one commit each: local snapshot v2 (`953210e`), expiry executor (`0b8d38b`), R9 name leftovers (below).

## 4. Owner decisions received (2026-11-06)

See the table at the top of `m05-v1-minimal-contract-DRAFT.md`: one-or-more own devices; unsigned TLS snapshot instead of R9; QR/short-code fingerprint confirmation pairing (external review required); proposals/identity/reviews in v1 scope; schema v10 approved; incarnation rotates only when a rollback is suspected. The list below is what remained before those answers and is partly resolved.

## 4b. Still open, grouped by who must decide

Needs the owner:
- **History bootstrap and R9.** If the R9 signed snapshot sidecar is dropped, how does a new device get history?
- **Incarnation rotation (R9-18).** Defer (re-pair after restore) or design the rotation action.
- **Pairing design.** Replace the PAKE evaluation with one reviewed pairing design. The PAKE lab cannot be deleted before this because the enrollment-ledger tests use it as their code-verification proof.
- **Scope of v1 replication** (mutable facets, reviews, proposals), and G5/G6/G7 policy.
- **Schema v10 activation** and the single production migration.

Does not need the owner (can proceed):
- Hosted CI run for the latest commit, and a physical ARM64 Android run.
- **Android emulator cross-device scenario for the baseline snapshot** (the old `signed-history` scenario was removed with R9; a baseline mode must be added to the harness and run on the emulator).
- Android compile check of the G4 removal.
- File splitting and warning cleanup. Most of the roughly 500 warnings are `dead_code` from the dormant stack and will disappear when it is wired in, so do not suppress them.
- Sync status contract for `ArthurClient` (types only, no behavior).

## 5. Reading guide

- Start with this file, then `m05-sync-contract.md` and the v1 draft.
- `m05-activation-readiness.md` (about 3,000 lines) is an append-only history of gates. Sections about G4 physical admission (8, 9, 14 and parts of 10 to 13) describe code that no longer exists.
- `m05-r9-signed-history.md` is written in Bulgarian.
