# M05 Sync Simplification Inventory

Date: 2026-11-07. Read-only analysis of branch `cleanup/m05-remove-g4-physical-admission` (nothing was changed to produce it). The goal set by the owner: **the whole sync functionality should be simple and robust.** This document sorts every sync area into keep, simplify, defer or remove, against the acceptance scenarios, so nothing stays only because it exists.

## 1. Method and limits

- Sizes are line counts of Rust and SQL files; "test" means test, lab, fixture and qualification files by name. Production figures were summed from the file sizes; test figures are rough estimates (about plus or minus 20 percent).
- "Reachable from production" comes from the compiler: a non-test `cargo check --lib` reports **458 dead-code warnings**, concentrated in `storage/journal` (138), `sync/security` (129), `bootstrap_store` (32), `sync_api/reducer` (27), `signed_import` (23) and `sync_store` (21). In addition, `mod sync` carries a blanket `allow(dead_code)`, which hides more. No Tauri command and no startup path calls the sync stack. **All of it is dormant.**
- Verdicts marked VERIFIED were checked by searching for users; the others are judgments from reading, and the "unknowns" in section 6 say what still has to be traced before acting.
- Correction to an earlier statement: the "nine candidate SQL files" are not the complexity. Eight of them are 8 to 38 lines each. The SQL weight is `m05_v10.sql` (1,201 lines, of which about 1,000 are 36 hand-written observer triggers). The importer complexity lives in Rust.

## 2. The filter: acceptance scenarios

From the original handoff, what sync must demonstrably do:

| | Scenario |
|---|---|
| S1 | An offline capture arrives on the other device with identical id, content, source, timestamp and project |
| S2 | Objects, provenance and revisions arrive intact; replaying an event creates zero duplicates |
| S3 | Concurrent edits keep both revision branches |
| S4 | A replicated pending proposal never auto-applies |
| S5 | A user relation is preserved; a model relation cannot overwrite it |
| S6 | An interrupted sync resumes without loss |
| S7 | A revoked device cannot read or write; credentials never enter payloads |
| S8 | Disabling sync leaves capture, recall and editing working |
| S9 | No paid model calls in routine acceptance |

Anything that serves none of these is a candidate to remove or defer.

## 3. Inventory

| Area | Production lines | Test lines | Serves | Verdict |
|---|---|---|---|---|
| Journal core: `storage.rs`, `stream.rs`, `writers.rs`, `sql_effects`, `anchor`, reducer (1,255), codec (2,148), core tables and observers in `m05_v10.sql` | about 6,700 Rust + 1,200 SQL | about 10,000 | S1-S6, S8 | **KEEP.** Simplify the 36 hand-written observer triggers by generating them from the entity catalog (as the quota triggers already are). |
| Local snapshot v2: `journal/snapshot.rs`, `sync_snapshots` and `sync_snapshot_rows` tables, their guard triggers, the writer adapters | 1,125 + schema | 1,327 | none | **REMOVED 2026-11-07 (`953210e`).** The bootstrap builds its image directly from the event log. No code outside the journal reads these tables, and no production caller invokes the four writer adapters. |
| Expiry executor: `journal/expiry.rs` and its writer adapter | 144 | 1,008 | none | **REMOVED 2026-11-07 (`0b8d38b`; re-add if the owner approves an expiry policy).** Policy is unapproved and nothing schedules it; the v9 reporting path stays. |
| Importer ledger and layered profiles: `sync_store.rs` (1,205), `g3.rs` (1,103), `g3_d4.rs` (512), `import_view`, candidate, G3, history and D4 SQL | about 2,900 | about 4,300 | S1-S5 | **SIMPLIFY.** Collapse the create-only, history and D4 layers into one profile with one installer. How much depends on the v1 scope decision (section 5). The highest-risk area; do it only with the existing tests as the safety net. |
| Bootstrap and baseline: `bootstrap_store.rs` (1,268), `sync_api/bootstrap.rs`, baseline code in `signed_import` | about 1,700 | about 2,000 | S1, S2 (new device) | **KEEP.** Bounded to 64 events today; paginated units only when real use demands them. |
| Bootstrap diagnostics: `bootstrap_trace.rs` (R9 capture diagnostics via an environment variable) | 108 | 0 | none | **KEPT, cleaned.** Correction: it is the 5-second capture watchdog, not only diagnostics. Only the R9 environment variable and name were removed; R9-named tests were renamed. |
| Signed layer and trust: `signed_import`, `signed`, `registry_verification`, `enrollment_store`, `enrollment`, `composition`, `possession`, `pairing_qr`, identity stores, `windows`/`android` key signing, `tls_identity` | about 4,700 | about 5,000 | S6, S7 | **KEEP.** This is the security core. The pairing proof still needs the external review. |
| Transport core: `tls`, `transport`, `transport_candidate` (637), `connected_endpoint`, engine (673), `trust`, protocol, ports | about 2,300 | about 4,000 | S1-S6 | **KEEP.** |
| LAN route policy and network monitoring: `route_candidate` (275), `route_observer` (147), `route_windows` (325), `network_watch` (373), `watch_android` (139), `watch_windows` (187), `runtime/lan_candidate` (971) | about 2,400 | about 1,100 | none directly | **DEFER (not yet traced).** It decides which route to dial and reacts to network changes. A QR code that carries address hints plus a user-initiated "Sync now" needs far less. Confirm separability from `transport_candidate` first. |
| Unsigned `LedgerCandidate` profile | small | most importer tests use it | none in production | **SIMPLIFY.** Keep only as a test double and mark it test-only; production speaks the signed profile. |
| Labs and harnesses: `tls_lab`, `tls_socket_lab`, `native_io_lab`, `tls_qualification`, `cross_device_qualification`, Android scripts | 0 | about 5,700 + 540 script lines | test infrastructure | **KEEP for now;** re-evaluate after pruning. |
| Test-only gates: 65 `cfg(test or android-identity-tests)` and 31 `allow(dead_code)` markers | n/a | n/a | n/a | These disappear when the stack is wired in. Do not add more. |
| App surface: `ArthurClient` sync contract, Tauri commands, pairing and status UI | 0 | 0 | S8 and the whole product | **MISSING.** The thing that makes all of the above real. |

## 4. Ranked simplification candidates

By lines removed times confidence:

1. **Local snapshot v2** (about 2,450 lines of code and tests, two tables, their triggers; also shrinks the quota trigger block from seven tables to five). Verified unused. Highest confidence.
2. **Expiry executor** (about 1,150 lines). Verified unused, no approved policy.
3. **R9 leftovers** (`bootstrap_trace.rs`, R9-named tests). Trivial.
4. **LAN route and monitoring layer** (about 2,400 lines of code). Medium confidence until the dependency trace is done.
5. **Layered importer collapse** (size unknown). High value for simplicity, high risk; second to the scope decision.
6. **Generate the 36 observer triggers** (about 1,000 lines of SQL become a generator and a drift test). Maintainability win with an existing proof pattern.

Roughly 3,700 lines of high-confidence removal (items 1 to 3), about 6,000 with item 4.

## 5. The scope lever

The biggest driver of importer complexity is the v1 decision to replicate proposals, identity decisions and reviews. The importer supports open proposals and claims; review transitions and historical reconstruction are not supported and are expensive to finish. A simpler rule that still meets S4 is to replicate them as pending items to review locally and never reconstruct a review history on the receiving device. That would let the importer drop the D4 mutable-transition and approval-reconstruction machinery. It contradicts the earlier scope answer, so it is the owner's call; the inventory in section 3 notes where it would apply.

## 6. Unknowns to resolve before cutting

- Dependency trace of the LAN route layer against `transport_candidate`, the engine and the runtime coordinator.
- Whether any journal test oracle relies on `snapshot.rs` types beyond the test files named above (expected: no).
- Exact importer size after collapsing the layers; needs a per-function trace through `g3.rs` and `g3_d4.rs`.
- Android: none of the sync pieces has run on a phone since R9 was removed.

## 7. Rules proposed to keep it simple

1. Nothing ships that serves none of S1 to S9.
2. One importer profile, one installer, one schema migration.
3. No candidate or lab type reachable outside test gates, and no new gate added.
4. Every feature must be explainable in a paragraph and have an end-to-end test through the real transport.
5. Measure before adding machinery (the scale work shows why: two ceilings were found only by measuring).

## 8. Proposed order

1. Remove items 1 to 3 in section 4 (low risk, large win), one commit each with the full suite.
2. Trace and then defer the LAN route layer.
3. Decide the scope lever (section 5), then collapse the importer layers.
4. Fold the schema into one v10 migration and generate the observers.
5. Build the thin end-to-end path (a capture on the phone reaching the desktop) through the app surface, so what remains is exercised for real.

## 9. LAN route layer trace (2026-11-07)

Result: **not separable by deletion. Do not remove; simplify later, if at all.**

- The layer is `route_candidate` (275), `route_observer` (147), `route_windows` (325), `network_watch` (373), `watch_android` (139), `watch_windows` (187) and `runtime/lan_candidate.rs` (971): about 2,400 lines.
- It is wired into the transport spine, not hung beside it:
  - `transport_candidate.rs` holds a `network_watch::Fence` and refuses to run when the fence is invalid (a connection is dropped when the route or interface changes). `connected_endpoint.rs` builds on `route_candidate::Observation`.
  - `transport.rs` parses the QR/manual address hint with `route_candidate::Hint::parse`; pairing needs it.
  - `sync/security/android.rs` (the JNI bridge), `native_io_lab`, `tls_socket_lab`, `tls_qualification` and the Android instrumentation scenarios 33 and 34 all call it. `runtime/mod.rs` owns a `lan_candidate::Coordinator`.
- What it protects: a synced connection must stay on the LAN route that was validated and must end when that route changes. That is a security property (no silent move to another network), so it is part of the transport guarantee, not optional monitoring.
- Consequence: cutting it means redesigning the connection-validity rule, not deleting files. Candidate simplifications that stay inside the layer: keep `Hint` parsing plus one "route still valid" check, and drop the per-platform watcher variants only if the phone stack proves a single OS callback is enough. That needs Android evidence first.
- Decision for the inventory: item 4 changes from DEFER to **KEEP for v1, revisit after the Android run**. The removable total from items 1 to 3 stands at about 3,700 lines, now done.

## 10. Importer layer trace (2026-11-07)

What exists: three stacked, test-installed import profiles, each a superset of the one below, selected at runtime by checking which policy tables exist.

| Layer | Installer | Adds | Heads table |
|---|---|---|---|
| G3 create-only | `g3::install` (`import_g3.sql`) | projects and captures, commit proofs, cursor | `import_g3_heads` |
| D3 history | `g3::install_history` (`import_history.sql`) | immutable history entities (runs, objects, revisions, parents, evidence), recall suppression | `import_history_heads` |
| D4 | `g3::install_d4` (`import_d4.sql`) | all 12 entities including relations, identity decisions, claims, proposals; bootstrap lifecycle | `import_d4_heads` (a copy of the two above plus its own rows) |

- Nothing production calls an installer; all are `cfg(test)` or Android-test gated. Only the runtime branches exist: `d4_installed` / `history_installed` are tested in about 12 places (`g3.rs` 694 and 1043, `stream.rs` 493, 622, 899, `sync_store.rs` 170, 184, 469, 545).
- The v1 scope (proposals, identity decisions and reviews replicated) needs the top layer, so the target is **one profile = D4, one installer, one heads table**. The scope lever in section 5 is not needed for this step.
- Test impact: 65 installer call sites. `sync_tests.rs` (38 tests) and `sync_r6_tests.rs` mostly install only the create-only layer and assert how that narrow profile behaves; `sync_d3_tests.rs` (17) installs create-only plus history. Under one profile, tests that prove "mutable entities are rejected unless D4 is installed" lose their meaning and are deleted or rewritten; the rest only need their fixture call changed.
- Staged plan, each stage its own commit with the full suite:
  1. One installer (`install_import_profile`) running all three scripts; fixtures' `install_g3`, `install_history`, `install_d4` collapse to one call; remove the runtime branches; review the tests that fail and delete only those whose subject (a narrower profile) no longer exists.
  2. Merge the three heads tables into one `import_heads` and drop the UNION reads and the copy in `import_d4.sql`.
  3. Fold the three SQL files and the three policy tables into the single v10 schema file (this is the "one migration" step of the order in section 8).
- Risk: highest-risk area. Stage 1 changes what many tests prove, so the list of deleted tests must be reviewed, not auto-pruned.

Stage 1 done 2026-11-07: one import installer (`g3::install` runs the create-only, history, bootstrap and D4 scripts together), one fixture (`install_import`), and the runtime profile branches are gone (`d4_installed` and `history_installed` removed). Test changes: `d3_04_05_06_unsupported_families...` was deleted because the narrow profile it proved no longer exists, and its second half (terminal review conflicts retain every alternative) was kept as `d3_05_terminal_review_conflicts_retain_all_alternatives`; `d3_06` now expects `ConflictRetained` (D4 behavior); in `r8_s04_s19` a forged zero-hash snapshot offer is no longer an error at `tick()` (bootstrap tables now always exist) but still never publishes or acknowledges. Bootstrap capture now always emits the D4 wire profile; the older wire profile `m05-bootstrap-immutable-v1` is still accepted on receive and is a candidate for removal in the next step. Suite: 1400 passed, 0 failed.

Stage 2 done 2026-11-07: one `import_heads` table (the former `import_d4_heads` definition). `import_g3_heads`, `import_history_heads`, their six guard triggers, the copy-in statement and the UNION reads are removed; the head-quota block is one query. Suite: 1400 passed, 0 failed. Stage 3 (fold the SQL files and policy tables into the v10 schema) and the older wire profile remain.

Stage 3 done 2026-11-07 (partial by design): the four profile files (`import_g3.sql`, `import_history.sql`, `import_bootstrap.sql`, `import_d4.sql`) are one `import_profile.sql` with one `include_str!`; the two unused policy tables (`import_history_policy`, `import_d4_policy`) and the dead `bootstrap_store::install` are gone. Suite: 1400 passed, 0 failed. **Not done:** folding this file, `import_candidate.sql`, the signed-profile and enrollment files into `m05_v10.sql`. The import tables depend on `import_candidate.sql` (members, events) and are installed by separate store code, and `m05_v10.sql` is guarded by exact catalog counts and reviewed DDL blocks in `m05-journal-migration-proof.md`. That fold is the production-migration design task (what ships in schema v10 and in what order), so it should be done together with activation, not as a cleanup.

Older wire profile removed 2026-11-07: `m05-bootstrap-immutable-v1` and `BOOTSTRAP_D4_PROFILE` are gone. One constant, `BOOTSTRAP_PROFILE`, keeps the value `m05-bootstrap-history-d4-v1`; validation accepts only it, and the profile-conditional branches in `bootstrap_store.rs` and the metadata-size bound in `sync_api/bootstrap.rs` are unconditional. Suite: 1400 passed, 0 failed. The importer collapse is finished except for the schema fold into v10 (see stage 3).

Observer triggers generated 2026-11-07: the 36 hand-written triggers in `m05_v10.sql` are now one generated block (`-- BEGIN/END GENERATED sync_observe triggers`) produced by `journal/observer_triggers_tests.rs` from the live table definitions (all columns except the local `seq`) and a 12-entry key list. The generated text is byte-identical to what was there. Guards: `committed_observer_sql_equals_the_generated_text` (fails when a column or key changes without regenerating; run `generate_observer_trigger_sql -- --ignored` with `OBSERVER_SQL_OUT`) and `every_observed_table_is_in_the_entity_catalog`. Suite: 1402 passed, 0 failed, 33 ignored.

