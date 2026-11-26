# M05 Cleanup — Step 0 Dependency Map

Status: READ-ONLY ANALYSIS, 2026-11-06. Branch `feature/nodes-integration`, HEAD `0635146`. No code was changed.
Method: line counts, `grep` for references and `Cargo.toml` inspection. Nothing was built or traced at the call-graph level, so every "removable" below must be re-proven by compiling and running the full suite after the removal.

## 1. Size of the sync surface

| Area | Lines |
|---|---|
| `sync/` | 9,958 |
| `sync_api/` | 4,625 |
| `storage/journal/` | 25,106 |
| `storage/` sync, security, enrollment, bootstrap, signed_* files and SQL | ~18,900 |
| **Sync-related total** | **~58,600** of ~132,500 Rust lines in the app |

Nine SQL candidate files (~1,240 lines) are loaded by 55 `include_str!` sites, mostly tests.
Production is still `SCHEMA_VERSION = 9`.

## 2. Candidates, with coupling

### G4 physical admission (REMOVE, preflight kept)
- Files: `journal/owned_vfs.rs` 655, `capacity.rs` 367, `admission.rs` 317, `admission_session.rs` 198, `fault_io.rs`, plus tests `physical_tests.rs` 1,214, `admission_tests.rs` 1,261, `import_physical_tests.rs` 434, `storage_fault_tests.rs` 661. About 5,000+ lines.
- Coupling is real but narrow:
  - `storage/journal/storage.rs` holds `physical: Option<PhysicalAdmission>`, binds it, and maps `JournalError::Admission(..)` to failure codes (`SpaceLow`, `RecoveryRequired`, `OperationTooLarge`, `SpaceUnknown`).
  - `storage/capture_store.rs:96,131` holds `_io_vfs: Option<Arc<OwnedVfs>>`.
  - Test fixtures (`sync_fixtures.rs`, `tls_qualification.rs`) also reference `fault_io` and admission.
- It is optional everywhere, so removal looks feasible. Keep the user-facing failure codes and feed them from a free-space preflight plus SQLite errors (`SQLITE_FULL`).
- Do not delete the separate logical quota (the 64 MiB / 256 event limits). Only the physical VFS layer goes.

### PAKE candidates (REPLACE — CORRECTED 2026-11-06: NOT cheap, coupled to the pairing design)
Correction after tracing the references for removal. The statement below that production code does not depend on `opaque-ke` is still true, but the lab is wired into the enrollment-ledger tests, so it cannot be deleted before the replacement pairing proof exists:
- `storage/security_pake_tests.rs` (529) is mostly **enrollment-ledger evidence** (durable attempt limits, concurrent reservations and restart, exact-key approval consumed atomically, expiry and key loss, reservation substitution, stale ticket). It uses `TransientVerifier` for the "wrong code" and "right code" proof, so those tests need a stand-in for code verification, not just deletion.
- `enrollment_store.rs` `record_qualification` takes `composition::lab::QualifiedPending`, which is produced only from the opaque-ke `ConfirmedExchange`.
- `composition.rs` (185) is also the TLS-exporter context binding used by `security_tls_tests.rs`. Part of it is worth keeping for any replacement.
- `security_android_instrumentation.rs` scenarios 19 to 25 and 28 to 31 call into these, and the Android Java test, `qualification/*.json` advisory files and the `verify-*.ps1` scripts reference them. The Android scenarios can only be re-verified on an emulator.
- Practical consequence: removing PAKE is a refactor with a design dependency (what proves "the person typed the right code or confirmed the right fingerprint"). Do it together with step 1 (pairing design), not before it.

(Original assessment, kept for the record:) PAKE candidates (REPLACE, cheap)
- `opaque-ke` is an optional dependency, plus a dev-dependency. It is used only by `sync/security/pake_qualification.rs` and `qualification_vectors.rs`.
- Production code does not depend on it. `native_security/mod.rs` is only 64 lines.
- Keep: `storage/enrollment_store.rs` 742 and the `enrollment_*.sql`, which hold the durable attempt limits and approval state. Keep TLS, since rustls/ring are real dependencies.
- Candidates to replace or retire: `pake_qualification.rs`, `composition.rs` (the PAKE composition lab), `security_pake_tests.rs` 529, and the N1 text in the docs.

### Multi-incarnation identity (DEFER, entangled)
- 31 files mention "incarnation". The heaviest are `signed_import.rs` 27, `sync_store.rs` 25, `journal/stream.rs` 19, `bootstrap_store.rs` 10, `journal/snapshot.rs` 10.
- Two different things share the name:
  1. The **journal stream incarnation**: each activation seals the prior one and mints a new UUID. This is core journal design and must stay.
  2. The **R9 composite accepted identity `(origin, incarnation)`** plus the missing rotation action. This is the blocker and the part to defer.
- Deferral is therefore not a deletion. It means rejecting a second accepted incarnation for an origin, which the code already does, and documenting "restore means re-pair".

### Signed originals, prefix seals, R9 bootstrap sidecar (SPLIT the decision)
- R8 (author signature per original) and R9 (signed snapshot manifest, sidecar tables, composite identity) are different layers.
- R9-only files: `storage/signed_bootstrap.rs` 515, `signed_history_tests.rs` 1,259, `sync_api/signed_bootstrap.rs` 142, `signed_profile_r9_candidate.sql` 27, plus the R9 protocol version 3 / mask 127 in `sync_api/protocol.rs`.
- R8 and shared: `signed_import.rs` 1,210 (serves both), `sync/security/signed.rs` 187, `signed_sync_tests.rs` 676, `signed_profile_fault_tests.rs` 845, plus the E2 enrollment/registry code.
- This revises my earlier advice. I said to drop forwarded author signatures entirely. The map shows R8 is hosted-green, small and self-contained. R9 is the part that is blocked and heavy. The safer cut is **drop R9, keep R8**, and decide separately about prefix seals.
- Open question for the owner: if R9 goes, how does a new device get history? Options are an unsigned-but-TLS-authenticated snapshot path (the existing `bootstrap_store.rs` D3/D4 path, currently gated by `ClosedTrust`) or ordinary paginated journal catch-up only.

### Test-only SQL installers (CONSOLIDATE)
- Files: `m05_v10.sql` 1,073, `import_candidate.sql`, `import_g3.sql`, `import_history.sql`, `import_d4.sql`, `import_bootstrap.sql`, `enrollment_candidate.sql`, `enrollment_e2.sql`, `signed_profile_candidate.sql`, `signed_profile_r9_candidate.sql`.
- Loaded by `execute_batch` in `g3.rs`, `bootstrap_store.rs`, `enrollment_store.rs` and test harnesses, not by `migrations.rs`. There is no migration step 10 yet.
- Consolidation needs a decision on which of these become production schema and in what order: the real v10 plus the `sync_*` tables, the import ledger, enrollment/registry, and (if kept) R8 signed originals.

## 3. Proposed removal order (each its own commit, full suite before and after)

1. **PAKE lab and N1 text** — lowest coupling, no production dependency.
2. **G4 physical admission** — optional fields; replace with preflight; keep failure codes.
3. **R9 bootstrap sidecar** — after the owner confirms the history-bootstrap decision above.
4. **Consolidate SQL into real migration step 10** — last, because it depends on what 1 to 3 leave behind.
5. File splitting, warning cleanup, and replacing the 2,971-line readiness doc.

## 4. Risks and unknowns
- Counts come from `grep`, so "admission" and "capacity" are generic words. Only the specific file names above were treated as G4.
- Removing tests removes evidence. Each removal should record which test names went away and why.
- The R9-vs-R8 split and the history-bootstrap fallback need an owner decision before step 3.
- The hosted CI run (`m05.yml`) has not been run for HEAD, so there is no hosted baseline to compare against yet.
