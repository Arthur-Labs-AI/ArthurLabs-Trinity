# M05 Trusted-Baseline Snapshot — Design (replaces R9)

Status: IMPLEMENTED in the signed-original profile on 2026-11-06 (Windows evidence only; R9 not yet removed; Android emulator run pending). See `signed_baseline_tests.rs` (baseline_01 to baseline_05). Owner decisions that drive it: new devices get history through an **unsigned snapshot over the authenticated, pinned TLS channel**, and rows from a paired device are **fully trusted** (v1: own devices only). R8 per-event author signatures stay for incremental sync. R9 (signed snapshot sidecar, multi-incarnation acceptance) is to be removed after this works.

## 1. Why this is more than a delegation

Today the signed profile `m05-signed-original-candidate-v1` (R8) turns the bootstrap feature bit off, the engine refuses `bootstrap()` and unsigned snapshot messages when `profile.signed()`, and `SignedImportStore` returns `Error::Protocol` for every `snapshot_*` method. Only R9 gives a new device history in a signed network.

Just enabling the existing unsigned snapshot path is not enough, because the signed importer accepts an event only when it extends a **locally signed accepted prefix** (E2 seals, bounded and re-verified against the real ledger). Snapshot-imported history has no author signatures, so the first signed incremental event after the snapshot would find no prefix to extend.

## 2. Proposed mechanism: a locally sealed trusted baseline

1. The receiver imports the snapshot with the existing unsigned bootstrap transaction (D3/D4 rules, bounds, atomic publish, rollback), inside the authenticated session.
2. In the same owner transaction it records, per source origin and incarnation, a **baseline seal at the snapshot's high-water mark H**, signed by the receiver's own OS-held key (the existing E2 seal mechanism) and marked `provenance = tls_baseline`.
3. Signed incremental events from that origin with sequence greater than H extend the baseline seal exactly like they extend any accepted prefix. Events at or below H are not re-requested.
4. `legacy_attested` rows from a trusted snapshot are accepted as the paired device's state ("fully trusted"). They do not create new creation authority for a *different* origin.
5. One incarnation per origin. A restore or key loss means the device re-pairs as a new device, so no multi-incarnation rule is needed.

## 3. Changes required

- `sync_api/protocol.rs`: keep feature bit 16 for the signed-original profile (or introduce a profile version) so both ends negotiate bootstrap; no downgrade to a profile without it.
- `sync/engine.rs`: remove the `SignedOriginalCandidate` refusal in `bootstrap()` and the signed-profile refusal of unsigned snapshot payloads (keep refusing them for any profile that does not negotiate bit 16).
- `storage/signed_import.rs`: implement `snapshot_capture/offer/chunk/publish/receipt` by delegating to the underlying store after `require_registry`, plus the baseline-seal write in the publish transaction.
- `storage/bootstrap_store.rs`: allow `legacy_attested` rows when the session is registry-authorized (today only local attestation or public inbox).
- Tests: a new Windows TLS test in the signed profile: capture on A, snapshot to B, then a post-H signed event from A, with a lost ACK, restart and reopen; plus tamper and revocation-during-transfer negatives.

## 4. Risks and checks

- Security trade-off, accepted by the owner for v1: a compromised paired device can inject history. This is out of the v1 threat model and must be revisited before any multi-user feature.
- Compatibility: enabling bit 16 changes R8 hello negotiation. There are no deployed peers; both ends are built from this repository.
- Must not weaken: revocation checks before COMMIT, atomic publish with rollback, bounded sizes, no applied ACK before a durable commit.
- R9 removal comes after this passes the same tests R9 passed (offer, partial chunks, lost ACK, revocation, reopen), and after the Android emulator run.

## 5. Order of work

1. Implement section 3 behind the existing test-only installers.
2. Port the relevant R9 scenarios to the baseline path.
3. Remove R9 (sidecar tables and SQL, `signed_bootstrap.rs`, protocol version 3, `SignedSnapshot*` payloads, R9 tests, E2/R9 dual table selection in `signed_import.rs`).
4. Run the full native suite, then the Android emulator exchange.
