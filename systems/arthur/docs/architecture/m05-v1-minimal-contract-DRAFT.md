# M05 v1 Minimal Contract

Status: **scope decisions recorded 2026-11-06** from the project lead's replies in chat (relayed from the owner decision list). Implementation of the items below is NOT done unless stated. The pairing proof still needs an external security review before release.

## Decisions recorded

| # | Decision |
|---|---|
| 1 | v1 is one account with one or more own devices. No sharing between accounts, no third-party forwarding, no cloud relay. |
| 2 | New devices get history through an **unsigned snapshot over the authenticated, pinned TLS channel**. The R9 signed snapshot sidecar and multi-incarnation acceptance are dropped. R8 per-event author signatures stay. After a restore or key loss the device re-pairs as a new device. |
| 3 | Pairing proof: QR code or short confirmation code over pinned TLS with a fingerprint-confirmation scheme (replaces the PAKE evaluation). Requires external review before release. |
| 4 | Proposals, identity decisions and historical reviews are in v1 scope. G5/G6/G7 policy stays deferred (proposals stay pending, review locally). Free-space preflight is optional. |
| 5 | Schema v10 activation is approved: one forward-only migration, with a populated-v9 upgrade test before activation. |

Open consequence of decision 4: those entity kinds are only partly supported by the importer today, so they are real work, not a flag.

Implementation status (2026-11-06): decision 2 is implemented on Windows (trusted baseline, R9 removed); Android emulator evidence for the new path is pending. Original draft text follows; items marked **DECISION** are now answered by the table above.

## 1. Product scope

A person has one account with two or more of their own devices (for example a phone and a desktop). Arthur keeps working fully offline on each device. When the devices can reach each other, they exchange logical data and converge, without losing captured data, rewriting history, or auto-approving model proposals.

Public release means many such users, each with their own small set of devices. It does **not** mean sharing between users or a cloud relay.

Non-goals for v1: sharing between accounts, third-party forwarding of another device's data, cloud or internet relay, background AutoSync policy, syncing provider credentials or secrets.

## 2. Threat model

In scope: a hostile local network (shared Wi-Fi), an unpaired device on the network, a lost or stolen paired device, replay of old messages, oversized or malformed payloads, a crash or full disk during sync.

Out of scope for v1: a malicious *paired* device of the same user, and a compromised OS.

## 3. What replicates

Required in v1: Projects, Captures, Knowledge objects with provenance, the append-only revision DAG, and relations with their origin (`user` beats `model`). A replicated pending Thought Evolution proposal stays pending; only a deliberate local review applies it.

**DECISION:** whether proposals, identity decisions and historical reviews are in the first release or a later increment. The code today supports them only partly; a partial graph must not be presented as full replication.

## 4. Trust and pairing

- Each device has a non-exportable signing key in Windows CNG or Android Keystore.
- Devices connect over mutual TLS 1.3 with pinned public keys and a channel binding.
- Pairing is explicit and human-approved: one device shows a QR code, the other scans it, and both screens show a short confirmation code. Revocation is durable and effective immediately.
- **DECISION:** the exact proof that binds the QR or code to the TLS channel (a reviewed PAKE versus a fingerprint-confirmation scheme). It needs external review before release. Until decided, the PAKE lab stays.

## 5. Change tracking and conflicts

- A transactional journal in the native store records every authoritative change with a stable event identity and a monotonic per-peer cursor. Wall-clock time is never used to resolve conflicts.
- Import preserves original IDs, timestamps and Unicode code-point provenance spans, and is idempotent: replaying an event creates zero duplicates.
- Concurrent edits keep both revision branches. No silent overwrite of the current head. Local selections and divergent operations are kept as alternatives for the user to resolve.

## 6. Storage and failure behavior

- Logical quotas bound incoming data. A full disk surfaces as a clear "storage full" status through SQLite's own error (`SQLITE_FULL`) and a transaction rollback; no acknowledgement is sent for an uncertain COMMIT, and the next session reconciles by event identity.
- Optional later step: a free-space preflight before large imports (not built).

## 7. Authorship signatures

- **DECISION:** keep per-event author signatures (R8) because they are small and already green on hosted CI, but drop the R9 signed snapshot sidecar and the multi-incarnation acceptance. After a device restore or key loss, the device re-pairs as a new device.

## 8. Upgrade and versioning

- One forward-only migration to schema v10 containing the journal tables, import ledger and enrollment tables, replacing the several test-installed SQL candidates. Needs a populated-v9 upgrade test before activation.
- Protocol version negotiation with no downgrade; an unknown newer peer must never corrupt local authoritative rows.

## 9. Acceptance (unchanged from the Phase 0 handoff)

Offline capture arrives with identical ID, content and timestamp; replay inserts zero duplicates; concurrent edits keep both branches; a replicated pending proposal never auto-applies; a user relation is never overwritten by a model relation; an interrupted sync resumes without loss; a revoked device cannot read or write new data; disabling sync leaves local capture, recall and editing working; routine acceptance makes no paid model calls.
