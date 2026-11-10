//! The pairing ceremony (QR mode, `m05-pairing-design-DRAFT.md` section 4): the messages two devices
//! exchange and the two drivers, one per device.
//!
//! Neither driver touches a socket. Each talks to a [`Wire`], which carries whole frames inside an
//! already established TLS 1.3 session, and each is told what that session proved ([`SessionFacts`]:
//! the two raw public keys and the exporter value). That keeps the ceremony testable between two
//! in-process devices, and the TLS endpoint a separate, small adapter.
//!
//! Flow (the issuer is the admin device that showed the QR code and is the TLS server):
//!
//! ```text
//! joiner                                         issuer
//!   Hello {enrollment, joiner key, nonce, name} ->   reserve an attempt BEFORE any proof work
//!   <- Challenge {reservation, issuer nonce}
//!   Proof {tag} ->                                   verify in constant time; wrong -> attempt spent
//!   <- Answer {tag}                                  joiner verifies it; then both hold one digest
//!   <- Pending                                       a person sees the name and key fingerprint
//!   <- Decision {approved, signed history}           admin signs the grant only after approval
//!   Receipt {signature} ->                           the grant is marked received
//! ```
//!
//! The issuer's lifetime (five minutes) is counted on its own monotonic clock; the joiner needs none.
//! Nothing here is a grant by itself: only the ledger's `approve` signs one, for the exact key and
//! exchange the person approved.
use super::capture_store::CaptureStore;
use super::enrollment_store::{accept_enrollment, NetworkRegistry, ENROLLMENT_LIFETIME};
use crate::async_util::BoxFuture;
use crate::native_security::{
    composition::{self, Context, Endpoint, SessionFacts},
    enrollment::{Action, Challenge, SignedUpdate},
    identity::{verify_identity, DeviceIdentityStore, Domain, PublicIdentity},
    pairing_qr::Invitation,
    possession::{JoinerSide, Verifier},
};
use crate::sync_api::security::{canonical, Result, SecurityError as E};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::future::Future;
use std::time::Duration;
use uuid::Uuid;

/// Protocol version carried in the first message.
const VERSION: u8 = 1;
/// A frame is at most this many bytes of JSON; anything longer is refused unread.
pub(crate) const MAX_FRAME: usize = 64 * 1024;
const MAX_NAME_CHARS: usize = 48;
/// How long the issuer waits for the joiner's receipt after sending the grant.
const RECEIPT_WAIT: u64 = 30;

/// One whole frame at a time, inside the TLS session.
pub(crate) trait Wire: Send {
    fn send<'a>(&'a mut self, frame: Vec<u8>) -> BoxFuture<'a, Result<()>>;
    fn recv<'a>(&'a mut self) -> BoxFuture<'a, Result<Vec<u8>>>;
}

/// What the person at the issuer sees before approving.
pub(crate) struct PendingDevice {
    /// Untrusted text the new device chose for itself.
    pub name: String,
    /// A short fingerprint of the new device's key, to compare with what it shows.
    pub fingerprint: String,
}
/// The human decision. `true` approves exactly this device and this exchange.
pub(crate) trait Approver: Send + Sync {
    fn decide<'a>(&'a self, pending: PendingDevice) -> BoxFuture<'a, bool>;
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
enum Message {
    Hello {
        v: u8,
        enrollment: Uuid,
        joiner: PublicIdentity,
        nonce: [u8; 32],
        name: String,
        /// The journal origin the new device writes under, for the admin to register in its grant.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<Uuid>,
    },
    Challenge {
        reservation: Uuid,
        nonce: [u8; 32],
    },
    Proof {
        tag: [u8; 32],
    },
    Answer {
        tag: [u8; 32],
    },
    Pending,
    Decision {
        approved: bool,
        history: Vec<Vec<u8>>,
    },
    Receipt {
        signature: Vec<u8>,
    },
    Refused {
        code: String,
    },
}

fn code_of(error: &E) -> &'static str {
    match error {
        E::Expired => "expired",
        E::Locked => "locked",
        E::Trust => "trust",
        E::Limit => "limit",
        E::Invalid => "invalid",
        _ => "state",
    }
}
fn error_of(code: &str) -> E {
    match code {
        "expired" => E::Expired,
        "locked" => E::Locked,
        "trust" => E::Trust,
        "limit" => E::Limit,
        "invalid" => E::Invalid,
        _ => E::State,
    }
}

async fn send(wire: &mut dyn Wire, message: &Message) -> Result<()> {
    let frame = serde_json::to_vec(message).map_err(|_| E::Invalid)?;
    if frame.len() > MAX_FRAME {
        return Err(E::Limit);
    }
    wire.send(frame).await
}
async fn receive(wire: &mut dyn Wire, wait: u64) -> Result<Message> {
    let frame = within(wait, wire.recv()).await?;
    if frame.len() > MAX_FRAME {
        return Err(E::Limit);
    }
    match serde_json::from_slice::<Message>(&frame).map_err(|_| E::Invalid)? {
        Message::Refused { code } => Err(error_of(&code)),
        other => Ok(other),
    }
}
async fn within<T>(seconds: u64, work: impl Future<Output = Result<T>>) -> Result<T> {
    match tokio::time::timeout(Duration::from_secs(seconds), work).await {
        Ok(result) => result,
        Err(_) => Err(E::Expired),
    }
}

fn random_nonce() -> Result<[u8; 32]> {
    let mut nonce = [0u8; 32];
    getrandom::fill(&mut nonce).map_err(|_| E::KeyUnavailable)?;
    if nonce == [0; 32] {
        return Err(E::KeyUnavailable);
    }
    Ok(nonce)
}
/// Untrusted display text: trimmed, bounded, no control characters.
fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(E::Invalid);
    }
    Ok(name.to_string())
}
/// Sixteen hex digits of the key's device id, in groups of four, for a person to compare.
pub(crate) fn fingerprint(key: &PublicIdentity) -> String {
    let id = key.device_id();
    let hex: String = id[..8].iter().map(|b| format!("{b:02x}")).collect();
    hex.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}
fn remaining(challenge: &Challenge, clock: &dyn Fn() -> u64) -> u64 {
    ENROLLMENT_LIFETIME.saturating_sub(clock().saturating_sub(challenge.started))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum IssuerOutcome {
    /// The device was approved and holds a grant; `received` says whether it confirmed receipt.
    Approved { received: bool },
    /// The person said no (or the invitation ran out while they decided).
    Rejected,
}

/// The issuer's half. On any failure the joiner is told a coarse code and the ledger keeps the
/// accounting it already did (an attempt is spent once a proof was asked for).
pub(crate) async fn run_issuer(
    wire: &mut dyn Wire,
    session: &SessionFacts,
    registry: &NetworkRegistry<'_>,
    admin: &dyn DeviceIdentityStore,
    challenge: &mut Challenge,
    approver: &dyn Approver,
    clock: &dyn Fn() -> u64,
) -> Result<IssuerOutcome> {
    let result = issuer(wire, session, registry, admin, challenge, approver, clock).await;
    if let Err(error) = &result {
        let _ = send(
            wire,
            &Message::Refused {
                code: code_of(error).into(),
            },
        )
        .await;
    }
    result
}

async fn issuer(
    wire: &mut dyn Wire,
    session: &SessionFacts,
    registry: &NetworkRegistry<'_>,
    admin: &dyn DeviceIdentityStore,
    challenge: &mut Challenge,
    approver: &dyn Approver,
    clock: &dyn Fn() -> u64,
) -> Result<IssuerOutcome> {
    // 1. The joiner's hello is read and checked BEFORE anything is spent.
    let first = receive(wire, remaining(challenge, clock)).await?;
    let Message::Hello {
        v,
        enrollment,
        joiner,
        nonce: joiner_nonce,
        name,
        origin: joiner_origin,
    } = first
    else {
        return Err(E::Invalid);
    };
    let admin_key = admin.public_identity()?;
    let name = clean_name(&name)?;
    verify_identity(&joiner)?;
    if v != VERSION || enrollment != challenge.id || joiner == admin_key || joiner_nonce == [0; 32]
    {
        return Err(E::Invalid);
    }
    // 2. One attempt is reserved before any proof work, shared with every other connection.
    let ticket = registry.reserve(challenge, clock())?;
    let issuer_nonce = random_nonce()?;
    let proof = async {
        let root = registry.root()?;
        let context = Context {
            enrollment: challenge.id,
            reservation: ticket.nonce,
            network: root.network,
            admin: admin_key.device_id(),
            admin_key: admin_key.clone(),
            sponsor: admin_key.clone(),
            issuer: admin_key.clone(),
            joiner: joiner.clone(),
            issuer_nonce,
            joiner_nonce,
            suite: composition::SUITE.into(),
            tls_server: Endpoint::Sponsor,
            proof_server: Endpoint::Sponsor,
            proof_client: Endpoint::Joiner,
        };
        let binding = composition::binding(&context, session)?;
        send(
            wire,
            &Message::Challenge {
                reservation: ticket.nonce,
                nonce: issuer_nonce,
            },
        )
        .await?;
        let Message::Proof { tag } = receive(wire, remaining(challenge, clock)).await? else {
            return Err(E::Invalid);
        };
        let secret = challenge.code.as_ref().ok_or(E::State)?;
        let verifier = Verifier::new(secret, *challenge.id.as_bytes(), admin_key.device_id())?;
        let (answer, confirmed) = verifier.answer(binding, &tag)?;
        Ok((context, binding, answer, confirmed.approval_digest()?))
    }
    .await;
    let (context, binding, answer, digest) = match proof {
        Ok(done) => done,
        Err(error) => {
            // The attempt is spent whatever went wrong after it was reserved.
            let _ = registry.failed(&ticket);
            return Err(error);
        }
    };
    // 3. Possession is proved inside this session: the ledger moves to human approval and the
    //    secret is erased.
    let hash = registry.record_confirmed(challenge, ticket, context, digest, clock())?;
    send(wire, &Message::Answer { tag: answer }).await?;
    send(wire, &Message::Pending).await?;
    // 4. A person decides, for at most what is left of the invitation's life.
    let pending = PendingDevice {
        name,
        fingerprint: fingerprint(&joiner),
    };
    let wait = remaining(challenge, clock);
    let approved = tokio::time::timeout(Duration::from_secs(wait), approver.decide(pending))
        .await
        .unwrap_or(false);
    if !approved {
        registry.cancel(challenge)?;
        send(
            wire,
            &Message::Decision {
                approved: false,
                history: Vec::new(),
            },
        )
        .await?;
        return Ok(IssuerOutcome::Rejected);
    }
    // 5. Only now does the admin sign a grant, for exactly this key and this exchange.
    let grant = registry.approve_with_origins(
        challenge.id,
        &joiner,
        hash,
        clock(),
        admin,
        joiner_origin.into_iter().collect(),
    )?;
    let history = registry
        .history()?
        .iter()
        .map(SignedUpdate::bytes)
        .collect::<Result<Vec<_>>>()?;
    send(
        wire,
        &Message::Decision {
            approved: true,
            history,
        },
    )
    .await?;
    // 6. The joiner's signed receipt closes the loop. Without it the grant stays recoverable.
    let received = match receive(wire, RECEIPT_WAIT).await {
        Ok(Message::Receipt { signature }) => registry
            .receipt(
                challenge.id,
                &joiner,
                &grant,
                clock(),
                binding.context,
                &signature,
            )
            .is_ok(),
        _ => false,
    };
    Ok(IssuerOutcome::Approved { received })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum JoinerOutcome {
    Paired,
    /// The person at the issuer said no.
    Rejected,
}

/// The joiner's half. `invitation` is what it scanned; `session.server` must be the issuer key the
/// invitation carries (that pin is what stops anyone else answering).
pub(crate) async fn run_joiner(
    wire: &mut dyn Wire,
    session: &SessionFacts,
    invitation: &Invitation,
    me: &dyn DeviceIdentityStore,
    name: &str,
    owner: &CaptureStore,
) -> Result<JoinerOutcome> {
    let name = clean_name(name)?;
    // The QR code authenticates the issuer: the TLS server must be that exact key and device.
    if session.server != invitation.issuer || invitation.admin != invitation.issuer.device_id() {
        return Err(E::Trust);
    }
    let joiner = me.public_identity()?;
    if session.client != joiner {
        return Err(E::Trust);
    }
    let nonce = random_nonce()?;
    send(
        wire,
        &Message::Hello {
            v: VERSION,
            enrollment: invitation.enrollment,
            joiner: joiner.clone(),
            nonce,
            name,
            origin: owner.journal_origin(),
        },
    )
    .await?;
    let Message::Challenge {
        reservation,
        nonce: issuer_nonce,
    } = receive(wire, ENROLLMENT_LIFETIME).await?
    else {
        return Err(E::Invalid);
    };
    let context = Context {
        enrollment: invitation.enrollment,
        reservation,
        network: invitation.network,
        admin: invitation.admin,
        admin_key: invitation.issuer.clone(),
        sponsor: invitation.issuer.clone(),
        issuer: invitation.issuer.clone(),
        joiner: joiner.clone(),
        issuer_nonce,
        joiner_nonce: nonce,
        suite: composition::SUITE.into(),
        tls_server: Endpoint::Sponsor,
        proof_server: Endpoint::Sponsor,
        proof_client: Endpoint::Joiner,
    };
    let binding = composition::binding(&context, session)?;
    let side = JoinerSide::new(&invitation.secret, *invitation.enrollment.as_bytes())?;
    let tag = side.proof(&binding.context);
    send(wire, &Message::Proof { tag }).await?;
    let Message::Answer { tag: answer } = receive(wire, ENROLLMENT_LIFETIME).await? else {
        return Err(E::Invalid);
    };
    // The issuer must prove it holds the secret too, in this same session.
    side.confirm(binding, &tag, &answer)?;
    // Wait for the person at the other device.
    let history = loop {
        match receive(wire, ENROLLMENT_LIFETIME).await? {
            Message::Pending => continue,
            Message::Decision {
                approved: false, ..
            } => return Ok(JoinerOutcome::Rejected),
            Message::Decision { history, .. } => break history,
            _ => return Err(E::Invalid),
        }
    };
    if history.is_empty() || history.len() > 4096 {
        return Err(E::Limit);
    }
    let history = history
        .iter()
        .map(|bytes| SignedUpdate::decode(bytes))
        .collect::<Result<Vec<_>>>()?;
    // The grant for THIS enrollment and THIS key, verified against the network and admin the
    // invitation named, before anything is stored.
    let grant = history
        .iter()
        .find(|u| {
            // The grant must register the origin this device announced, if it announced one.
            matches!(&u.body.action, Action::Grant { device, enrollment, origins, .. }
                if *enrollment == invitation.enrollment
                    && *device == joiner
                    && owner.journal_origin().is_none_or(|own| origins.contains(&own)))
        })
        .ok_or(E::Trust)?
        .bytes()?;
    accept_enrollment(
        owner,
        joiner.peer_id(),
        invitation.network,
        invitation.admin,
        invitation.enrollment,
        &history,
    )?;
    // The signed receipt lets the issuer mark the grant received and stop offering it.
    let request = canonical(&(
        invitation.network,
        invitation.enrollment,
        &joiner,
        Sha256::digest(&grant).to_vec(),
        binding.context,
    ))?;
    let signature = me.sign_domain_separated(Domain::EnrollmentReceipt, &request)?;
    send(wire, &Message::Receipt { signature }).await?;
    Ok(JoinerOutcome::Paired)
}
