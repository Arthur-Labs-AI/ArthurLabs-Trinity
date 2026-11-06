//! Pairing possession proof for the QR flow (Mode A of `m05-pairing-design-DRAFT.md`).
//!
//! The issuer shows a QR code carrying a fresh 128-bit [`PairingSecret`]. Both
//! devices derive one HMAC key from it and prove possession in both directions,
//! over the channel-binding context digest (which already contains the TLS 1.3
//! exporter, both public keys, the enrollment and network ids). A relayed or
//! replayed proof from another session therefore does not verify.
//!
//! This is NOT a password-authenticated key exchange: the secret is high-entropy
//! and is never typed, so there is nothing to guess offline. It is also NOT a
//! release adapter: live pairing stays closed (`N1_AUDIT_PENDING`) until the
//! design has had an independent security review.
//!
//! Both endpoints run in the lab here: comparing the two sides' results is a test
//! oracle, not a message available to either remote endpoint. The HMAC key from
//! `ring` is not zeroized by the library on drop; only the secret itself is erased.
use super::enrollment::PairingSecret;
use super::{canonical, Result, SecurityError as E};
use ring::{hkdf, hmac};
use sha2::{Digest, Sha256};

const INFO: &[u8] = b"arthur-pairing-v1";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binding {
    pub context: [u8; 32],
    pub enrollment: [u8; 16],
    pub issuer: [u8; 32],
}
pub(crate) struct ConfirmedExchange {
    binding: Binding,
    transcript: [u8; 32],
}
impl ConfirmedExchange {
    pub fn matches(&self, expected: Binding) -> bool {
        self.binding == expected
    }
    pub fn approval_digest(&self) -> Result<[u8; 32]> {
        // Public metadata digest of the verified proofs, not key material.
        let bytes = canonical(&(
            "arthur-pairing-confirmed-v1",
            self.binding.context,
            self.transcript,
        ))?;
        Ok(Sha256::digest(bytes).into())
    }
}
/// Deterministic damage applied to one proof, to show every path refuses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    None,
    /// The issuer's answer is corrupted.
    IssuerProof,
    /// The joiner's proof is corrupted.
    JoinerProof,
    /// The joiner's proof was made for a different session context.
    ReplayedJoinerProof,
}

fn derive(secret: &PairingSecret, enrollment: &[u8; 16]) -> hmac::Key {
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, enrollment).extract(secret.expose());
    let okm = prk
        .expand(&[INFO], hmac::HMAC_SHA256)
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    hmac::Key::from(okm)
}
fn message(role: &[u8], context: &[u8; 32]) -> Vec<u8> {
    let mut m = Vec::with_capacity(role.len() + 1 + 32);
    m.extend_from_slice(role);
    m.push(0);
    m.extend_from_slice(context);
    m
}
fn flip(tag: &mut [u8]) {
    tag[0] ^= 1;
}

/// Issuer-side state: the key derived from the secret that was put in the QR code.
pub(crate) struct Verifier {
    key: hmac::Key,
    enrollment: [u8; 16],
    issuer: [u8; 32],
}
impl Verifier {
    pub fn new(secret: &PairingSecret, enrollment: [u8; 16], issuer: [u8; 32]) -> Result<Self> {
        if enrollment == [0; 16] || issuer == [0; 32] {
            return Err(E::Invalid);
        }
        Ok(Self {
            key: derive(secret, &enrollment),
            enrollment,
            issuer,
        })
    }
    /// Runs both directions. `presented` is the secret the joiner scanned.
    pub fn authenticate(
        &self,
        presented: &PairingSecret,
        joiner: Binding,
        issuer: Binding,
        fault: Fault,
    ) -> Result<ConfirmedExchange> {
        if joiner.enrollment != self.enrollment
            || issuer.enrollment != self.enrollment
            || joiner.issuer != self.issuer
            || issuer.issuer != self.issuer
            || joiner.context != issuer.context
        {
            return Err(E::Trust);
        }
        // Joiner proves possession.
        let joiner_key = derive(presented, &self.enrollment);
        let proof_context = if fault == Fault::ReplayedJoinerProof {
            let mut other = joiner.context;
            other[0] ^= 1;
            other
        } else {
            joiner.context
        };
        let mut joiner_tag = hmac::sign(&joiner_key, &message(b"joiner", &proof_context))
            .as_ref()
            .to_vec();
        if fault == Fault::JoinerProof {
            flip(&mut joiner_tag);
        }
        // Issuer verifies in constant time (ring's `verify`), then answers.
        hmac::verify(&self.key, &message(b"joiner", &issuer.context), &joiner_tag)
            .map_err(|_| E::Trust)?;
        let mut issuer_tag = hmac::sign(&self.key, &message(b"issuer", &issuer.context))
            .as_ref()
            .to_vec();
        if fault == Fault::IssuerProof {
            flip(&mut issuer_tag);
        }
        hmac::verify(
            &joiner_key,
            &message(b"issuer", &joiner.context),
            &issuer_tag,
        )
        .map_err(|_| E::Trust)?;
        let mut transcript = Sha256::new();
        transcript.update(b"arthur-pairing-proofs-v1");
        transcript.update(&joiner_tag);
        transcript.update(&issuer_tag);
        Ok(ConfirmedExchange {
            binding: issuer,
            transcript: transcript.finalize().into(),
        })
    }
}

fn secret(byte: u8) -> PairingSecret {
    PairingSecret::from_bytes([byte; 16]).expect("non-zero secret")
}
fn binding(context: u8, enrollment: u8) -> Binding {
    Binding {
        context: [context; 32],
        enrollment: [enrollment; 16],
        issuer: [3; 32],
    }
}
fn require(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(E::State)
    }
}
/// The right secret confirms, binds the exact session and gives a stable digest.
pub(crate) fn confirmation_cases() -> Result<()> {
    let v = Verifier::new(&secret(1), [5; 16], [3; 32])?;
    let ok = v.authenticate(&secret(1), binding(9, 5), binding(9, 5), Fault::None)?;
    require(ok.matches(binding(9, 5)) && !ok.matches(binding(8, 5)))?;
    let again = v.authenticate(&secret(1), binding(9, 5), binding(9, 5), Fault::None)?;
    require(ok.approval_digest()? == again.approval_digest()?)?;
    let other = v.authenticate(&secret(1), binding(8, 5), binding(8, 5), Fault::None)?;
    require(ok.approval_digest()? != other.approval_digest()?)
}
/// A wrong secret, every fault and every binding mismatch are refused.
pub(crate) fn negative_cases() -> Result<()> {
    let v = Verifier::new(&secret(1), [5; 16], [3; 32])?;
    let refused = |presented: u8, j: Binding, i: Binding, f: Fault| {
        v.authenticate(&secret(presented), j, i, f).is_err()
    };
    require(refused(2, binding(9, 5), binding(9, 5), Fault::None))?;
    for fault in [
        Fault::IssuerProof,
        Fault::JoinerProof,
        Fault::ReplayedJoinerProof,
    ] {
        require(refused(1, binding(9, 5), binding(9, 5), fault))?;
    }
    // The two endpoints must agree on the context digest.
    require(refused(1, binding(9, 5), binding(8, 5), Fault::None))?;
    // A different enrollment id or issuer is a different session.
    require(refused(1, binding(9, 6), binding(9, 6), Fault::None))?;
    let mut other_issuer = binding(9, 5);
    other_issuer.issuer = [4; 32];
    require(refused(1, other_issuer, other_issuer, Fault::None))?;
    // The same secret under another enrollment id derives a different key.
    let b = Verifier::new(&secret(1), [6; 16], [3; 32])?;
    require(
        b.authenticate(&secret(1), binding(9, 5), binding(9, 5), Fault::None)
            .is_err(),
    )?;
    require(Verifier::new(&secret(1), [0; 16], [3; 32]).is_err())?;
    require(Verifier::new(&secret(1), [5; 16], [0; 32]).is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_secret_confirms_and_binds_the_exact_session() {
        confirmation_cases().unwrap();
    }
    #[test]
    fn a_wrong_secret_every_fault_and_every_mismatch_are_refused() {
        negative_cases().unwrap();
    }
}
