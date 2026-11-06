# M05 Pairing Design — DRAFT FOR EXTERNAL REVIEW

Status: proposal, 2026-11-06. **Owner decision: QR mode only (Mode A) for v1.** Mode B is out of scope for v1 and kept only as a recorded alternative. Mode A's possession proof, QR invitation codec, 128-bit pairing secret and the re-pointed ledger tests ARE implemented behind the dormant test gates (live pairing, listener and dialer remain closed pending the review). It replaces the PAKE-based "six-digit Add Device" step of `m05-lan-personal-network.md` section 4 with a fingerprint-confirmation scheme over pinned TLS, as decided for v1 (see `m05-v1-minimal-contract-DRAFT.md`). Everything else in that document (single admin, signed registry, grants, revocation, attempt accounting, human approval) stays. This is an engineering design, not a security certification: it must be reviewed by an independent cryptographer or security engineer before any code ships, and the review questions are listed in section 9.

## 1. Goal and non-goals

Goal: let a person add their own second device (phone, desktop) to their Arthur Network on a hostile local network, so that afterwards the two devices recognise each other by pinned public keys and nothing else.

Non-goals: pairing a stranger's device, remote pairing over the internet, recovery after losing every device, multiple admins, and any change to the registry, grant, revocation or journal rules.

Threat model (from the v1 contract): hostile LAN, unpaired device on the network, lost or stolen paired device, replay, malformed or oversized input, crash at any step. Out of scope: a malicious already-paired device, a compromised OS, and someone who can both see the QR code and sit on the network during the 120-second window (see 7.3).

## 2. Why not a short code over PAKE, and why not a bare 6-digit comparison

- The PAKE route needed an audited library. None of the three candidates qualified (`m05-activation-readiness.md` sections 18 to 20), so it was blocked.
- A 6-digit number alone is only about 20 bits. If it is derived from a key exchange that nobody has authenticated, an attacker in the middle can try keys until both sides show the same digits, which costs on the order of a million trials. So a short code is safe only if the attacker must commit to its key before it learns the other side's value (section 5).
- A QR code can carry 128 bits of secret plus the issuer's key fingerprint across a channel the attacker does not control (the camera), which removes the weak-secret problem entirely. That is why the QR flow is the primary mode.

## 3. Roles

- **Issuer**: an already-trusted device (admin or sponsor). It shows the QR code (or the short code) and later approves the new device. It listens on a temporary pairing endpoint.
- **Joiner**: the new device. It has already created its permanent signing identity locally (existing CNG or Keystore identity). It scans the QR code (or enters the address) and dials the issuer.
- Phone to desktop is the normal case: the desktop shows the QR code, the phone scans it. A desktop without a camera never needs to scan.
- The admin signs the grant (existing registry). If the issuer is a non-admin sponsor and the admin is unreachable, the UI says pending and does not invent authority (existing rule).

## 4. Mode A (primary): QR code over pinned TLS

### 4.1 QR payload (version 1, about 150 bytes before encoding)

`version`, `networkId` (16 bytes), `adminKeyFingerprint` (32), `issuerPublicKey` (65, SEC1 P-256), `enrollmentId` (16), `secret` (16, fresh CSPRNG), and up to 4 untrusted address hints. The payload carries no expiry: the 120-second life is enforced by the issuer on a monotonic clock, so the joiner needs no clock. Encoded as base64url of canonical bytes, with a checksum. The secret is shown only inside the QR and never as text, and is not written to storage, logs, notifications or the clipboard.

### 4.2 Handshake

1. Joiner scans the QR code and checks the payload shape and version. It does not trust the address hints.
2. Joiner dials the hint and starts the existing mutual TLS 1.3 with raw public keys (RFC 7250). It **pins the issuer's key from the QR code**; a different key aborts. The issuer accepts any joiner key for this isolated enrollment endpoint only, which exposes no sync API (existing rule).
3. Both sides compute the existing channel-binding context digest (enrollment id, network id, admin fingerprint, ordered issuer and joiner public keys, nonces, suite, TLS exporter value) from `composition.rs`.
4. Possession proof, both directions, with `k = HKDF-SHA256(secret, salt = enrollmentId, info = "arthur-pairing-v1")`:
   - joiner sends `HMAC(k, "joiner" || contextDigest)`;
   - issuer verifies it in constant time, then sends `HMAC(k, "issuer" || contextDigest)`;
   - joiner verifies it.
   Because the digest contains the TLS exporter, a relayed or replayed proof from another connection does not verify.
5. Only after the proof, the issuer shows the pending device (display name is untrusted text, plus a short fingerprint of the joiner key) and asks for explicit approval. Rejection or expiry erases the secret and leaves no membership. No data is sent before approval.
6. On approval the admin signs the grant for exactly that key; the grant and the consumed enrollment are persisted atomically before success is sent (existing `enrollment_store` behaviour). A lost final response is recovered with the same key and enrollment id without a second grant (existing rule).

### 4.3 Properties we rely on

- The issuer is authenticated to the joiner by the key from the QR code. A network attacker cannot impersonate the issuer.
- The joiner is authenticated to the issuer by knowledge of a 128-bit secret that only the QR code carries, bound to this TLS session. Guessing it online is infeasible, so the five-attempt budget protects availability rather than secrecy.
- Nothing about the secret is ever derived from a human-typable value, so there is no offline-guessing exposure.

## 5. Mode B (NOT in v1, recorded alternative): short confirmation code with commitment

Used only when a camera is not available (for example desktop to desktop). It is weaker in usability and needs more review, so I recommend shipping Mode A first and treating Mode B as a follow-up.

1. Joiner dials the issuer's address (typed or discovered), starting the same TLS 1.3 with raw public keys. Neither key is pinned yet, so the only thing allowed is this isolated flow.
2. **Commit then reveal**, before any digits exist:
   - joiner sends `C = SHA-256("commit" || nonceJ || joinerKey)`;
   - issuer replies with `nonceI`;
   - joiner reveals `nonceJ`, and the issuer checks it against `C`.
3. Both sides compute `SAS = first 6 decimal digits of HKDF(contextDigest || nonceI || nonceJ)` (using the TLS exporter inside `contextDigest`), shown on both screens.
4. The person compares the two screens. **Each device requires its own explicit "digits match" confirmation**, and the issuer's approval of the joiner is the existing human approval step.
5. Because the joiner committed to `nonceJ` before seeing `nonceI`, an attacker in the middle cannot adjust its key after seeing the other side's value, so its chance of matching digits is about one in a million per attempt. The attempt limits (5 shared attempts, 120 seconds, lockout, device-wide counters) apply exactly as before and cap the attacker's attempts.
6. After a match, both devices pin each other's keys, and the grant follows as in 4.2 step 6.

Residual risk of Mode B: about 1/1,000,000 per attempt times 5 attempts per challenge, plus user inattention (clicking "match" without comparing). This is why the human approval screen must show the joiner's key fingerprint and why Mode A is preferred.

## 6. State, limits and persistence (unchanged from the existing ledger)

`e_enrollments` states `issued`, `reserved` (attempt reserved before proof work), `approval`, `consumed`, `expired`, `cancelled`, `locked`. 120-second life by monotonic time, five unsuccessful attempts shared across connections, durable device-wide abuse counters across restarts, one outstanding challenge, restart cancels every unresolved challenge, wall-clock rollback never extends life. The secret and any proof material live only in protected process memory and are erased on use, expiry or cancel (zeroize). These rules already exist in `enrollment_store.rs` and are exercised by `security_pake_tests.rs`.

## 7. Threats and decisions

| Threat | Handling |
|---|---|
| Attacker on the LAN dials the issuer and guesses | Mode A: needs the 128-bit secret. Mode B: commitment limits it to about 1e-6 per attempt, five attempts. |
| Attacker impersonates the issuer | Mode A: joiner pins the key from the QR. Mode B: caught only if the person compares digits. |
| Relay or replay of a valid proof | Proof is bound to the TLS exporter and the enrollment id; one-use. |
| Lost, expired or restarted challenge | Cancelled on restart; a new challenge needs a deliberate local action. |
| Attacker photographs or reads the QR code | See 7.3. |
| Denial of enrollment by exhausting attempts | Accepted (as in the existing design); limits are not weakened. |
| Rogue approval ("click through") | Approval shows the joiner key fingerprint and is bound to that candidate and enrollment. |

### 7.3 QR exposure

Whoever can see the QR code during its 120-second window and reach the network can pair, but the person still has to approve the device on the issuer and sees an unknown device name and fingerprint. Mitigations: show the QR only after an explicit action, hide it on timeout, never put it in notifications or logs, discourage screenshots (Android secure-window flag where available), and make the approval prompt clear. This is a residual risk for the owner to accept.

## 8. What changes in the code

Keep as they are: `enrollment_store.rs` (reservations, attempts, approval, grants, consumption), `registry_verification.rs`, `composition.rs` context binding, `tls_identity.rs` and the TLS raw-public-key engine, the signed registry and revocation.

Replace (DONE 2026-11-06 for Mode A):
- `sync/security/pake_qualification.rs` and `qualification_vectors.rs` (opaque-ke exchange and RFC vectors) with a small `possession.rs`: HKDF, HMAC proofs, constant-time verify, zeroizing secret. It uses crates already in the tree (`ring` supplies HKDF and HMAC); no new cryptography dependency.
- `composition::lab::QualifiedPending` is produced from the verified possession proof instead of `ConfirmedExchange`. `SyntheticPakeConfirmation` goes away.
- Mode B only: a commitment and SAS module with the same style of tests.

Rework the tests in `security_pake_tests.rs` to prove the same ledger behaviours (durable five-attempt budget, concurrent reservations, restart, exact-key approval consumed atomically, expiry and key loss, reservation substitution, stale ticket) with the possession proof as the "right or wrong code" input. Add: wrong secret, replayed proof on another session, proof for another enrollment, wrong pinned issuer key, QR payload fuzz (truncation, wrong version, checksum), and a Mode B commitment-adaptation test.

Remove after the replacement passes: `opaque-ke`, `rand` and `argon2` qualification dependencies, `qualification/*.json` advisory files and the dependency-verification scripts for them, and the PAKE sections' Android instrumentation scenarios (19 to 25, 28 to 31 are re-pointed, not deleted).

New UI and platform work (not in this design): QR rendering on the issuer, camera scanning on Android (CAMERA permission; dependency choice and privacy review needed, for example CameraX with a barcode decoder), and the pairing screens.

## 9. Questions for the external reviewer

1. Is HKDF-SHA256 from a 128-bit QR secret, with HMAC proofs over a context digest that includes the TLS 1.3 exporter, a sound key-confirmation construction here? Is the exporter label and context choice right (RFC 9266 `EXPORTER-Channel-Binding`)?
2. Is pinning the issuer key from the QR code and accepting an unpinned joiner key on the isolated endpoint safe against unknown-key-share and reflection attacks? Are the role labels sufficient?
3. Mode B: does commit-then-reveal with a 6-digit SAS give the claimed one-in-a-million bound with RFC 7250 raw public keys in TLS 1.3? Is 6 digits acceptable, or should it be 8?
4. Is the five-attempt, 120-second budget appropriate when Mode A makes guessing infeasible?
5. Any issue with the grant and receipt recovery flow (existing) interacting with the new proof?

## 10. Open decisions for the owner

- ~~Ship Mode A alone first or both~~ Decided: Mode A only.
- Accept the QR exposure residual risk in 7.3.
- Android QR scanning dependency and the CAMERA permission.
- Whether the approval screen on the issuer is mandatory even in Mode A (recommended: yes).
