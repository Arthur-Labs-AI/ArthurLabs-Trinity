//! Public signed metadata only. No live pairing producer.
use super::{canonical, identity::*, Result, SecurityError as E};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;
#[derive(Clone)]
pub(crate) struct Root {
    pub network: Uuid,
    pub admin: PublicIdentity,
    pub epoch: i64,
    pub digest: [u8; 32],
}
// A read-only registry snapshot; NOT cryptographic channel evidence and cannot
// construct a release VerifiedSession. The owner rechecks it under its SQL lock.
#[derive(Clone)]
pub(crate) struct MembershipBinding {
    pub(crate) root: Root,
    pub(crate) local: Uuid,
    pub(crate) peer: PublicIdentity,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Role {
    Admin,
    Member,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub(crate) enum Action {
    Genesis {
        admin: PublicIdentity,
    },
    Grant {
        device: PublicIdentity,
        role: Role,
        capabilities: u8,
        enrollment: Uuid,
        expires: u64,
        origins: Vec<Uuid>,
    },
    Revoke {
        device: PublicIdentity,
    },
    /// The admin registers journal origins for an existing member, so the events that device writes
    /// under them can be told apart from anyone else's.
    Origins {
        device: PublicIdentity,
        origins: Vec<Uuid>,
    },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Update {
    pub network: Uuid,
    pub epoch: i64,
    pub previous: [u8; 32],
    pub action: Action,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignedUpdate {
    pub body: Update,
    pub signature: Vec<u8>,
}
impl Update {
    pub fn validate(&self) -> Result<()> {
        if self.network.get_version_num() != 4 || !(1..=4096).contains(&self.epoch) {
            return Err(E::Invalid);
        }
        match &self.action {
            Action::Genesis { admin } => {
                if self.epoch != 1 || self.previous != [0; 32] {
                    return Err(E::Invalid);
                }
                verify_identity(admin)?;
            }
            Action::Grant {
                device,
                role,
                capabilities,
                enrollment,
                expires,
                origins,
            } => {
                verify_identity(device)?;
                if *role != Role::Member
                    || !matches!(capabilities, 1..=3)
                    || enrollment.get_version_num() != 4
                    || *expires == 0
                    || *expires > i64::MAX as u64
                    || origins.len() > 64
                    || origins.iter().any(Uuid::is_nil)
                    || origins
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                        != origins.len()
                {
                    return Err(E::Invalid);
                }
            }
            Action::Revoke { device } => verify_identity(device)?,
            Action::Origins { device, origins } => {
                verify_identity(device)?;
                if origins.is_empty()
                    || origins.len() > 64
                    || origins.iter().any(Uuid::is_nil)
                    || origins
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                        != origins.len()
                {
                    return Err(E::Invalid);
                }
            }
        }
        Ok(())
    }
    pub fn hash(&self) -> Result<[u8; 32]> {
        digest(Domain::Registry, &canonical(self)?)
    }
}
impl SignedUpdate {
    pub fn sign(body: Update, identity: &dyn DeviceIdentityStore) -> Result<Self> {
        body.validate()?;
        let signature = identity.sign_domain_separated(Domain::Registry, &canonical(&body)?)?;
        Ok(Self { body, signature })
    }
    pub fn verify(&self, admin: &PublicIdentity) -> Result<()> {
        self.body.validate()?;
        verify(
            admin,
            Domain::Registry,
            &canonical(&self.body)?,
            &self.signature,
        )
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        canonical(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 16384 {
            return Err(E::Limit);
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| E::Invalid)?;
        if canonical(&value)? != bytes {
            return Err(E::Invalid);
        }
        value.body.validate()?;
        if value.signature.len() != 64 {
            return Err(E::Signature);
        }
        Ok(value)
    }
}
/// 128-bit one-use pairing secret carried only inside the QR code (see
/// m05-pairing-design-DRAFT.md, Mode A). No Debug, Clone, Serialize, string
/// formatting or hash. Sixteen bytes are erased on Drop; this is not a guarantee
/// against privileged crash/swap access.
pub(crate) struct PairingSecret(Zeroizing<[u8; 16]>);
impl PairingSecret {
    pub fn generate() -> Result<Self> {
        Self::with_random(|out| getrandom::fill(out).map_err(|_| E::KeyUnavailable))
    }
    /// A secret decoded from a scanned invitation. The all-zero value is never valid.
    pub(super) fn from_bytes(bytes: [u8; 16]) -> Result<Self> {
        let secret = Zeroizing::new(bytes);
        if *secret == [0; 16] {
            return Err(E::Invalid);
        }
        Ok(Self(secret))
    }
    pub(super) fn with_random(mut random: impl FnMut(&mut [u8]) -> Result<()>) -> Result<Self> {
        for _ in 0..8 {
            let mut bytes = Zeroizing::new([0u8; 16]);
            random(bytes.as_mut())?;
            if *bytes != [0; 16] {
                return Ok(Self(bytes));
            }
        }
        Err(E::KeyUnavailable)
    }
    /// Only the invitation encoder and the proof derivation read the bytes.
    pub(super) fn expose(&self) -> &[u8; 16] {
        &self.0
    }
    #[cfg(any(test, all(target_os = "android", feature = "android-identity-tests")))]
    pub fn inspect(&self) -> &[u8; 16] {
        &self.0
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transcript {
    pub enrollment: Uuid,
    pub network: Uuid,
    pub admin: [u8; 32],
    pub issuer: PublicIdentity,
    pub joiner: PublicIdentity,
    pub suite: String,
    pub issuer_nonce: [u8; 32],
    pub joiner_nonce: [u8; 32],
    pub exporter: [u8; 32],
}
impl Transcript {
    pub fn hash(&self) -> Result<[u8; 32]> {
        verify_identity(&self.issuer)?;
        verify_identity(&self.joiner)?;
        if self.suite != "arthur-enrollment-candidate-v1"
            || self.issuer == self.joiner
            || self.issuer_nonce == [0; 32]
            || self.joiner_nonce == [0; 32]
            || self.issuer_nonce == self.joiner_nonce
            || self.exporter == [0; 32]
        {
            return Err(E::Invalid);
        }
        let mut h = Sha256::new();
        h.update(b"arthur-enrollment-binding-v1\0issuer\0joiner\0");
        h.update(canonical(self)?);
        Ok(h.finalize().into())
    }
}
pub(crate) struct Attempt {
    pub(crate) enrollment: Uuid,
    pub(crate) nonce: Uuid,
    pub(crate) boot: Uuid,
}
pub(crate) struct CandidateProof {
    pub(super) transcript: Transcript,
    pub(super) ticket: Attempt,
}
impl CandidateProof {
    // Synthetic metadata proof ONLY. No release code can turn peer bytes into it.
    #[cfg(test)]
    pub fn fixture(ticket: Attempt, transcript: Transcript) -> Self {
        Self { transcript, ticket }
    }
    pub(crate) fn parts(&self) -> (&Attempt, &Transcript) {
        (&self.ticket, &self.transcript)
    }
}
pub(crate) struct Challenge {
    pub id: Uuid,
    pub(crate) started: u64,
    pub(crate) boot: Uuid,
    pub(crate) code: Option<PairingSecret>,
}
impl Challenge {
    pub fn erase(&mut self) {
        self.code.take();
    }
}
pub(crate) fn live_pairing() -> Result<()> {
    Err(E::N1AuditPending)
}
