//! The pairing endpoint: the real TCP + TLS 1.3 (raw public keys) transport under the pairing
//! ceremony in `pairing_ceremony.rs`.
//!
//! Two sides, both started only by a person:
//! * [`PairingHost`] is the issuer (the admin device that shows the QR code). It listens while one
//!   invitation is alive and serves one connection at a time. It stops, and closes the socket, when
//!   a device is paired, the person refuses, the five minutes pass, the ledger locks, or someone
//!   cancels it. Nothing starts it but a call from the app.
//! * [`join`] is the new device: it dials the addresses in the QR code and pins the issuer's key
//!   from the same code.
//!
//! TLS proves only key possession here. The server key is pinned by the QR code; the client key is
//! whatever key the new device brings, and the ceremony binds it (with the TLS exporter) into the
//! possession proof and the human approval. A device that merely connects is nobody.
use super::{
    device_identity_store::OwnedDeviceIdentity,
    enrollment_store::{NetworkRegistry, ENROLLMENT_LIFETIME},
    pairing_ceremony::{run_issuer, run_joiner, Approver, IssuerOutcome, JoinerOutcome, Wire},
    tls_identity::OwnedTlsKey,
};
use crate::async_util::BoxFuture;
use crate::native_security::{
    composition::SessionFacts,
    identity::{verify_identity, DeviceIdentityStore, PublicIdentity},
    pairing_qr::Invitation,
    tls::{self, CertificateRole},
};
use crate::runtime::NativeRuntime;
use crate::sync_api::security::{Result, SecurityError as E};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, SubjectPublicKeyInfoDer, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
    sign::CertifiedKey,
    DigitallySignedStruct, DistinguishedName, SignatureScheme,
};
use std::{
    fmt,
    future::Future,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, OnceLock},
    task::Poll,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Notify,
    time::timeout,
};

const ALPN: &[u8] = b"arthur-pairing-v1";
/// The TLS handshake of one connection must finish within this.
pub(super) const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);
/// The joiner is a program: each frame it owes the issuer arrives within this.
pub(super) const PEER_WAIT: Duration = Duration::from_secs(30);
/// The joiner may wait for a person to approve; never longer than the invitation lives plus slack.
const APPROVAL_WAIT: Duration = Duration::from_secs(ENROLLMENT_LIFETIME + 30);
pub(super) const CONNECT_WAIT: Duration = Duration::from_secs(5);
const EXPORTER_LABEL: &[u8] = b"EXPORTER-Channel-Binding";
use super::pairing_ceremony::MAX_FRAME;

/// Seconds on a monotonic clock that starts with the process.
pub(crate) fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs() + 1
}

/// Only addresses on the local network (or this machine) are served or dialled.
pub(crate) fn local_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || a.is_link_local() || a.is_loopback(),
        IpAddr::V6(a) => {
            let first = a.segments()[0];
            a.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

// ---- TLS configuration -------------------------------------------------------------------------

/// Accepts exactly one raw public key (`Some`), or any well-formed P-256 key (`None`: the server
/// accepting a device it has never seen). Either way the handshake signature must verify, so the
/// peer really holds the key it presented.
struct Pin {
    spki: Option<Vec<u8>>,
    role: CertificateRole,
    /// An extra rule on the key (for example "is a member of the group"); `None` adds none.
    allow: Option<Allow>,
}
/// Whether a peer's key may connect.
pub(super) type Allow = Arc<dyn Fn(&PublicIdentity) -> bool + Send + Sync>;
impl fmt::Debug for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PairingPin")
    }
}
fn refused() -> rustls::Error {
    rustls::Error::General("pairing_tls_refused".into())
}
/// The raw key a peer sent, as a checked identity.
pub(super) fn identity_of(spki: &[u8]) -> Result<PublicIdentity> {
    let prefix = &tls::SPKI_PREFIX;
    if spki.len() != prefix.len() + 65 || spki[..prefix.len()] != *prefix {
        return Err(E::Invalid);
    }
    let identity = PublicIdentity::from_sec1(spki[prefix.len()..].to_vec())?;
    verify_identity(&identity)?;
    Ok(identity)
}
impl Pin {
    fn check(
        &self,
        certificate: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
    ) -> std::result::Result<(), rustls::Error> {
        if !chain.is_empty() {
            return Err(refused());
        }
        match &self.spki {
            Some(pinned) if certificate.as_ref() != pinned.as_slice() => Err(refused()),
            _ => {
                let identity = identity_of(certificate.as_ref()).map_err(|_| refused())?;
                match &self.allow {
                    Some(allow) if !allow(&identity) => Err(refused()),
                    _ => Ok(()),
                }
            }
        }
    }
    fn signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.check(certificate, &[])?;
        tls::validate_message(self.role, message).map_err(|_| refused())?;
        if signature.scheme != SignatureScheme::ECDSA_NISTP256_SHA256 {
            return Err(refused());
        }
        rustls::crypto::verify_tls13_signature_with_raw_key(
            message,
            &SubjectPublicKeyInfoDer::from(certificate.as_ref()),
            signature,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }
}
impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        self.check(end, chain)?;
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Err(refused())
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.signature(msg, cert, sig)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP256_SHA256]
    }
    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}
impl ClientCertVerifier for Pin {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(
        &self,
        end: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> std::result::Result<ClientCertVerified, rustls::Error> {
        self.check(end, chain)?;
        Ok(ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Err(refused())
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.signature(msg, cert, sig)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP256_SHA256]
    }
    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

fn certified(key: Arc<OwnedTlsKey>) -> Arc<CertifiedKey> {
    Arc::new(CertifiedKey::new(
        vec![CertificateDer::from(tls::spki(key.identity()))],
        key,
    ))
}
fn server_config(key: Arc<OwnedTlsKey>) -> Result<Arc<rustls::ServerConfig>> {
    server_config_for(key, None, ALPN)
}
/// The server side for a protocol name; `allow` limits which client keys may connect.
pub(super) fn server_config_for(
    key: Arc<OwnedTlsKey>,
    allow: Option<Allow>,
    alpn: &[u8],
) -> Result<Arc<rustls::ServerConfig>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| E::Invalid)?
        .with_client_cert_verifier(Arc::new(Pin {
            spki: None,
            role: CertificateRole::Client,
            allow,
        }))
        .with_cert_resolver(Arc::new(
            rustls::server::AlwaysResolvesServerRawPublicKeys::new(certified(key)),
        ));
    config.send_tls13_tickets = 0;
    config.max_early_data_size = 0;
    config.alpn_protocols = vec![alpn.to_vec()];
    Ok(Arc::new(config))
}
fn client_config(
    key: Arc<OwnedTlsKey>,
    issuer: &PublicIdentity,
) -> Result<Arc<rustls::ClientConfig>> {
    client_config_for(key, issuer, ALPN)
}
/// The client side for a protocol name, pinned to exactly one server key.
pub(super) fn client_config_for(
    key: Arc<OwnedTlsKey>,
    issuer: &PublicIdentity,
    alpn: &[u8],
) -> Result<Arc<rustls::ClientConfig>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| E::Invalid)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin {
            spki: Some(tls::spki(issuer)),
            role: CertificateRole::Server,
            allow: None,
        }))
        .with_client_cert_resolver(Arc::new(
            rustls::client::AlwaysResolvesClientRawPublicKeys::new(certified(key)),
        ));
    config.resumption = rustls::client::Resumption::disabled();
    config.enable_early_data = false;
    config.alpn_protocols = vec![alpn.to_vec()];
    Ok(Arc::new(config))
}
// ---- framing -----------------------------------------------------------------------------------

/// Length-prefixed frames (u32, big endian) over any async byte stream.
pub(super) struct Frames<S> {
    pub(super) stream: S,
    pub(super) wait: Duration,
}
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Wire for Frames<S> {
    fn send<'a>(&'a mut self, frame: Vec<u8>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if frame.is_empty() || frame.len() > MAX_FRAME {
                return Err(E::Limit);
            }
            let mut out = Vec::with_capacity(4 + frame.len());
            out.extend_from_slice(&(frame.len() as u32).to_be_bytes());
            out.extend_from_slice(&frame);
            timeout(self.wait, async {
                self.stream.write_all(&out).await?;
                self.stream.flush().await
            })
            .await
            .map_err(|_| E::Expired)?
            .map_err(|_| E::State)
        })
    }
    fn recv<'a>(&'a mut self) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move {
            timeout(self.wait, async {
                let mut length = [0u8; 4];
                self.stream
                    .read_exact(&mut length)
                    .await
                    .map_err(|_| E::State)?;
                let length = u32::from_be_bytes(length) as usize;
                if length == 0 || length > MAX_FRAME {
                    return Err(E::Limit);
                }
                let mut frame = vec![0u8; length];
                self.stream
                    .read_exact(&mut frame)
                    .await
                    .map_err(|_| E::State)?;
                Ok(frame)
            })
            .await
            .map_err(|_| E::Expired)?
        })
    }
}

/// What a finished handshake proved: TLS 1.3, our protocol, and the exporter both sides share.
fn export<T>(connection: &rustls::ConnectionCommon<T>) -> Result<[u8; 32]> {
    if connection.protocol_version() != Some(rustls::ProtocolVersion::TLSv1_3)
        || connection.alpn_protocol() != Some(ALPN)
    {
        return Err(E::Trust);
    }
    let exported = connection
        .export_keying_material([0u8; 32], EXPORTER_LABEL, Some(&[]))
        .map_err(|_| E::Trust)?;
    if exported == [0; 32] {
        return Err(E::Trust);
    }
    Ok(exported)
}
pub(super) fn peer_key<T>(connection: &rustls::ConnectionCommon<T>) -> Result<PublicIdentity> {
    match connection.peer_certificates() {
        Some([only]) => identity_of(only.as_ref()),
        _ => Err(E::Trust),
    }
}

// ---- the new device ----------------------------------------------------------------------------

/// The new device: dial the addresses from the QR code, pin the issuer's key from the same code and
/// run the ceremony. `runtime` is this device's own store and OS key.
pub(crate) async fn join(
    runtime: &Arc<NativeRuntime>,
    invitation: &Invitation,
    name: &str,
) -> Result<JoinerOutcome> {
    let me = OwnedDeviceIdentity::open_or_create(runtime.store())?;
    let mine = me.public_identity()?;
    let key = OwnedTlsKey::production(runtime.clone(), mine.clone(), CertificateRole::Client)?;
    let connector = tokio_rustls::TlsConnector::from(client_config(key, &invitation.issuer)?);
    let mut last = E::Invalid;
    for hint in invitation.hints.iter().filter(|h| local_network(h.ip())) {
        let socket = match timeout(CONNECT_WAIT, TcpStream::connect(hint)).await {
            Ok(Ok(socket)) => socket,
            _ => {
                last = E::State;
                continue;
            }
        };
        let server = ServerName::try_from("arthur.invalid").map_err(|_| E::Invalid)?;
        let stream = match timeout(HANDSHAKE_WAIT, connector.connect(server, socket)).await {
            Ok(Ok(stream)) => stream,
            // The pin did not match, or the peer is not what the QR code said: stop, do not retry
            // another address as if it were a network problem.
            Ok(Err(_)) => return Err(E::Trust),
            Err(_) => {
                last = E::Expired;
                continue;
            }
        };
        let facts = {
            let connection = stream.get_ref().1;
            SessionFacts {
                server: peer_key(connection)?,
                client: mine.clone(),
                exporter: export(connection)?,
            }
        };
        let mut wire = Frames {
            stream,
            wait: APPROVAL_WAIT,
        };
        return run_joiner(&mut wire, &facts, invitation, &me, name, runtime.store()).await;
    }
    Err(last)
}

/// Why a join did not finish, in the few ways a screen can tell a person about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JoinFailure {
    /// No address in the code answered.
    Unreachable,
    /// The device that answered is not the one the code came from.
    Trust,
    /// The code ran out, or nothing answered in time.
    Expired,
    Other,
}

/// How a started join ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JoinEnd {
    Paired,
    /// The person at the other device refused.
    Rejected,
    Cancelled,
    Failed(JoinFailure),
}

/// One join in progress on its own thread, so a screen can poll it and cancel it. Dropping the
/// handle cancels it.
pub(crate) struct PairingJoin {
    cancel: Arc<Notify>,
    outcome: Arc<Mutex<Option<JoinEnd>>>,
}
impl PairingJoin {
    pub fn start(
        runtime: Arc<NativeRuntime>,
        invitation: Invitation,
        name: String,
    ) -> Result<Self> {
        let cancel = Arc::new(Notify::new());
        let outcome = Arc::new(Mutex::new(None));
        {
            let (cancel, outcome) = (cancel.clone(), outcome.clone());
            std::thread::Builder::new()
                .name("arthur-pairing-join".into())
                .spawn(move || {
                    let end = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map(|rt| {
                            rt.block_on(async {
                                match race(cancel.notified(), join(&runtime, &invitation, &name))
                                    .await
                                {
                                    Race::First(()) => JoinEnd::Cancelled,
                                    Race::Second(Ok(JoinerOutcome::Paired)) => JoinEnd::Paired,
                                    Race::Second(Ok(JoinerOutcome::Rejected)) => JoinEnd::Rejected,
                                    Race::Second(Err(error)) => JoinEnd::Failed(match error {
                                        E::Trust => JoinFailure::Trust,
                                        E::State => JoinFailure::Unreachable,
                                        E::Expired => JoinFailure::Expired,
                                        _ => JoinFailure::Other,
                                    }),
                                }
                            })
                        })
                        .unwrap_or(JoinEnd::Failed(JoinFailure::Other));
                    if let Ok(mut slot) = outcome.lock() {
                        *slot = Some(end);
                    }
                })
                .map_err(|_| E::State)?;
        }
        Ok(Self { cancel, outcome })
    }
    /// `None` while the join is still going.
    pub fn outcome(&self) -> Option<JoinEnd> {
        self.outcome.lock().ok().and_then(|slot| *slot)
    }
    pub fn cancel(&self) {
        self.cancel.notify_one();
    }
}
impl Drop for PairingJoin {
    fn drop(&mut self) {
        self.cancel.notify_one();
    }
}

// ---- the issuer --------------------------------------------------------------------------------

/// How a hosted invitation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostOutcome {
    /// A device was approved and holds its grant.
    Paired,
    /// The person refused the device.
    Rejected,
    /// The invitation ran out its time.
    Expired,
    /// Someone cancelled it.
    Cancelled,
    /// Too many wrong attempts, or the ledger refused to go on.
    Closed,
}

/// One live invitation and the listener serving it. Dropping the handle cancels it.
pub(crate) struct PairingHost {
    cancel: Arc<Notify>,
    outcome: Arc<Mutex<Option<HostOutcome>>>,
    /// The address of the device that last connected (the one that paired, once it has).
    peer: Arc<Mutex<Option<IpAddr>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl PairingHost {
    /// Starts hosting: creates the network on first use, issues one invitation (five minutes),
    /// opens the listener and returns the invitation to show as a QR code. `addresses` are this
    /// device's own local-network addresses to put in the code.
    pub fn start(
        runtime: Arc<NativeRuntime>,
        approver: Arc<dyn Approver>,
        addresses: &[IpAddr],
    ) -> Result<(Self, Invitation)> {
        Self::start_for(
            runtime,
            approver,
            addresses,
            Duration::from_secs(ENROLLMENT_LIFETIME),
        )
    }
    /// `lifetime` is how long the listener stays open; the ledger separately refuses any proof
    /// after its own five minutes.
    pub(crate) fn start_for(
        runtime: Arc<NativeRuntime>,
        approver: Arc<dyn Approver>,
        addresses: &[IpAddr],
        lifetime: Duration,
    ) -> Result<(Self, Invitation)> {
        let addresses: Vec<IpAddr> = addresses
            .iter()
            .copied()
            .filter(|ip| local_network(*ip))
            .collect();
        if addresses.is_empty() || addresses.len() > crate::native_security::pairing_qr::MAX_HINTS {
            return Err(E::Invalid);
        }
        let (invitation, challenge, listener) = {
            let registry = NetworkRegistry::candidate(runtime.store())?;
            let admin = OwnedDeviceIdentity::open_or_create(runtime.store())?;
            let root = match registry.root() {
                Ok(root) => root,
                Err(_) => registry.create_network(&admin)?,
            };
            // The admin's own journal origin is registered to it, so what it writes can be
            // attributed (a group made before this existed gets it now).
            if let Some(origin) = runtime.store().journal_origin() {
                registry.register_admin_origin(&admin, origin)?;
            }
            if root.admin.device_id() != admin.public_identity()?.device_id() {
                // Only the admin device invites (delegation is a later, separate decision).
                return Err(E::Trust);
            }
            let boot = runtime.pairing_boot()?;
            let mut challenge = registry.issue(boot, now())?;
            let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, 0))
                .map_err(|_| E::State)
                .and_then(|l| l.set_nonblocking(true).map(|_| l).map_err(|_| E::State));
            let listener = match listener {
                Ok(listener) => listener,
                Err(error) => {
                    let _ = registry.cancel(&mut challenge);
                    return Err(error);
                }
            };
            let port = listener.local_addr().map_err(|_| E::State)?.port();
            let hints = addresses
                .iter()
                .map(|ip| SocketAddr::new(*ip, port))
                .collect();
            let invitation = match Invitation::issue(
                &challenge,
                root.network,
                admin.public_identity()?,
                hints,
            ) {
                Ok(invitation) => invitation,
                Err(error) => {
                    let _ = registry.cancel(&mut challenge);
                    return Err(error);
                }
            };
            (invitation, challenge, listener)
        };
        let cancel = Arc::new(Notify::new());
        let outcome = Arc::new(Mutex::new(None));
        let peer = Arc::new(Mutex::new(None));
        let thread = {
            let (cancel, outcome, peer) = (cancel.clone(), outcome.clone(), peer.clone());
            std::thread::Builder::new()
                .name("arthur-pairing-host".into())
                .spawn(move || {
                    let result = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map(|rt| {
                            rt.block_on(serve(
                                runtime, approver, listener, challenge, lifetime, cancel, peer,
                            ))
                        })
                        .unwrap_or(HostOutcome::Closed);
                    if let Ok(mut slot) = outcome.lock() {
                        *slot = Some(result);
                    }
                })
                .map_err(|_| E::State)?
        };
        Ok((
            Self {
                cancel,
                outcome,
                peer,
                thread: Some(thread),
            },
            invitation,
        ))
    }
    /// `None` while the invitation is still live.
    pub fn outcome(&self) -> Option<HostOutcome> {
        self.outcome.lock().ok().and_then(|slot| *slot)
    }
    /// Where the device that last connected was.
    pub fn last_peer(&self) -> Option<IpAddr> {
        self.peer.lock().ok().and_then(|slot| *slot)
    }
    /// Stops hosting: the socket closes and the secret is erased.
    pub fn cancel(&self) {
        self.cancel.notify_one();
    }
    /// Waits for the host to finish (after `cancel`, a pairing or the end of the time).
    pub fn finish(mut self) -> HostOutcome {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.outcome().unwrap_or(HostOutcome::Closed)
    }
}
impl Drop for PairingHost {
    fn drop(&mut self) {
        self.cancel.notify_one();
    }
}

async fn serve(
    runtime: Arc<NativeRuntime>,
    approver: Arc<dyn Approver>,
    listener: std::net::TcpListener,
    mut challenge: crate::native_security::enrollment::Challenge,
    lifetime: Duration,
    cancel: Arc<Notify>,
    last_peer: Arc<Mutex<Option<IpAddr>>>,
) -> HostOutcome {
    let Ok(listener) = TcpListener::from_std(listener) else {
        return end(&runtime, &mut challenge, HostOutcome::Closed);
    };
    let deadline = tokio::time::Instant::now() + lifetime;
    let outcome = loop {
        let (socket, peer) = match race(stop(&cancel, deadline), listener.accept()).await {
            Race::First(outcome) => break outcome,
            Race::Second(Ok(accepted)) => accepted,
            Race::Second(Err(_)) => continue,
        };
        if !local_network(peer.ip()) {
            continue;
        }
        if let Ok(mut slot) = last_peer.lock() {
            *slot = Some(peer.ip());
        }
        // One connection at a time; a slow or silent one is cut off by its own timeouts, and the
        // time left on the invitation or a cancel interrupts it too.
        let attempt = serve_one(&runtime, &*approver, socket, &mut challenge);
        let result = match race(stop(&cancel, deadline), attempt).await {
            Race::First(outcome) => break outcome,
            Race::Second(result) => result,
        };
        match result {
            Ok(IssuerOutcome::Approved { .. }) => break HostOutcome::Paired,
            Ok(IssuerOutcome::Rejected) => break HostOutcome::Rejected,
            Err(_) if challenge.code.is_none() => break HostOutcome::Closed,
            Err(_) => {}
        }
    };
    drop(listener);
    end(&runtime, &mut challenge, outcome)
}
/// Closes the invitation in the ledger (erasing the secret if it is still there).
fn end(
    runtime: &Arc<NativeRuntime>,
    challenge: &mut crate::native_security::enrollment::Challenge,
    outcome: HostOutcome,
) -> HostOutcome {
    // Always close the row: once a proof is recorded the secret is already gone but the enrollment
    // still waits for approval, and an abandoned one would block every later code. `cancel` only
    // touches unfinished enrollments, so a completed pairing is left as it is.
    if let Ok(registry) = NetworkRegistry::candidate(runtime.store()) {
        let _ = registry.cancel(challenge);
    }
    challenge.erase();
    outcome
}
async fn serve_one(
    runtime: &Arc<NativeRuntime>,
    approver: &dyn Approver,
    socket: TcpStream,
    challenge: &mut crate::native_security::enrollment::Challenge,
) -> Result<IssuerOutcome> {
    let admin = OwnedDeviceIdentity::reopen(runtime.store())?;
    let mine = admin.public_identity()?;
    let key = OwnedTlsKey::production(runtime.clone(), mine.clone(), CertificateRole::Server)?;
    let acceptor = tokio_rustls::TlsAcceptor::from(server_config(key)?);
    let stream = timeout(HANDSHAKE_WAIT, acceptor.accept(socket))
        .await
        .map_err(|_| E::Expired)?
        .map_err(|_| E::Trust)?;
    let facts = {
        let connection = stream.get_ref().1;
        SessionFacts {
            server: mine,
            client: peer_key(connection)?,
            exporter: export(connection)?,
        }
    };
    let registry = NetworkRegistry::candidate(runtime.store())?;
    let mut wire = Frames {
        stream,
        wait: PEER_WAIT,
    };
    run_issuer(
        &mut wire, &facts, &registry, &admin, challenge, approver, &now,
    )
    .await
}

pub(super) enum Race<A, B> {
    First(A),
    Second(B),
}
/// Whichever future finishes first (the first one wins a tie); the other is dropped.
pub(super) async fn race<A: Future, B: Future>(a: A, b: B) -> Race<A::Output, B::Output> {
    let mut a = Box::pin(a);
    let mut b = Box::pin(b);
    std::future::poll_fn(|cx| {
        if let Poll::Ready(value) = a.as_mut().poll(cx) {
            return Poll::Ready(Race::First(value));
        }
        if let Poll::Ready(value) = b.as_mut().poll(cx) {
            return Poll::Ready(Race::Second(value));
        }
        Poll::Pending
    })
    .await
}
/// Finishes when the person cancels or the time is up.
async fn stop(cancel: &Notify, deadline: tokio::time::Instant) -> HostOutcome {
    match race(cancel.notified(), tokio::time::sleep_until(deadline)).await {
        Race::First(()) => HostOutcome::Cancelled,
        Race::Second(()) => HostOutcome::Expired,
    }
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod abandoned_approval_tests {
    use super::*;
    use crate::storage::{
        device_identity_store::OwnedDeviceIdentity, pairing_ceremony::PendingDevice,
    };
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A person who has been asked but has not answered yet.
    struct Undecided(Arc<AtomicBool>);
    impl Approver for Undecided {
        fn decide<'a>(&'a self, _: PendingDevice) -> BoxFuture<'a, bool> {
            self.0.store(true, Ordering::SeqCst);
            Box::pin(std::future::pending())
        }
    }

    struct Device(Arc<NativeRuntime>, tempfile::TempDir);
    impl Device {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            Self(NativeRuntime::acquire(dir.path()).unwrap(), dir)
        }
    }
    impl Drop for Device {
        fn drop(&mut self) {
            if let Ok(identity) = OwnedDeviceIdentity::reopen(self.0.store()) {
                let _ = identity.invalidate_identity();
            }
        }
    }

    #[test]
    fn cancelling_while_a_device_awaits_approval_still_allows_a_new_code() {
        let (admin, joiner) = (Device::new(), Device::new());
        let loopback = [IpAddr::from([127, 0, 0, 1])];
        let asked = Arc::new(AtomicBool::new(false));
        let (host, invitation) = PairingHost::start(
            admin.0.clone(),
            Arc::new(Undecided(asked.clone())),
            &loopback,
        )
        .unwrap();
        let joining = {
            let runtime = joiner.0.clone();
            std::thread::spawn(move || {
                tauri::async_runtime::block_on(join(&runtime, &invitation, "Pixel phone"))
            })
        };
        for _ in 0..200 {
            if asked.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(asked.load(Ordering::SeqCst), "the joiner reached approval");
        host.cancel();
        assert_eq!(host.finish(), HostOutcome::Cancelled);
        let _ = joining.join().unwrap();
        // The abandoned invitation must not occupy the single active slot.
        let again = PairingHost::start(
            admin.0.clone(),
            Arc::new(Undecided(Arc::new(AtomicBool::new(false)))),
            &loopback,
        );
        assert!(
            again.is_ok(),
            "a new code could not be created: {:?}",
            again.err()
        );
    }
}
