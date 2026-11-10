//! The link between devices that are already paired: a small listener and a connection test.
//!
//! The listener runs only while sync is ON and this device belongs to a group. It speaks TLS 1.3 with
//! raw public keys and lets a connection through only if the key it brings belongs to an enabled
//! device of this device's own signed group. Anyone else is refused in the handshake, before a byte of
//! application data. The test connects to a paired device with its key pinned, sends a ping and
//! checks the answer. No user data crosses this link yet.
use super::{
    device_identity_store::OwnedDeviceIdentity,
    enrollment_store::group_members,
    pairing_ceremony::{fingerprint, Wire},
    pairing_endpoint::{
        client_config_for, local_network, peer_key, race, server_config_for, Allow, Frames, Race,
        CONNECT_WAIT, HANDSHAKE_WAIT, PEER_WAIT,
    },
    tls_identity::OwnedTlsKey,
};
use crate::native_security::{
    identity::{DeviceIdentityStore, PublicIdentity},
    tls::CertificateRole,
};
use crate::runtime::{
    peer_sync::{self, StoreFactory, SyncChannel, SyncReport, SYNC_HELLO},
    NativeRuntime,
};
use crate::sync_api::security::{Result, SecurityError as E};
use crate::sync_peers::PeerBook;
use rustls::pki_types::ServerName;
use std::{
    net::{IpAddr, SocketAddr},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Instant,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Notify,
    time::timeout,
};

/// The port every device listens on for its paired devices.
pub(crate) const LINK_PORT: u16 = 47631;
pub(super) const LINK_ALPN: &[u8] = b"arthur-link-v1";
const PING: &[u8; 17] = b"ARTHUR-LINK-PING1";
const PONG: &[u8; 17] = b"ARTHUR-LINK-PONG1";
/// At most this many connections are served at once; more are dropped.
const MAX_OPEN: usize = 8;

/// A finished TLS stream as the bytes of a sync session, whichever side of the handshake it was.
struct TlsChannel<C, S>(rustls::StreamOwned<C, std::net::TcpStream>)
where
    C: std::ops::DerefMut<Target = rustls::ConnectionCommon<S>>,
    S: rustls::SideData;
impl<C, S> SyncChannel for TlsChannel<C, S>
where
    C: std::ops::DerefMut<Target = rustls::ConnectionCommon<S>> + Send,
    S: rustls::SideData,
{
    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        self.0.write_all(bytes)?;
        self.0.flush()
    }
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Read;
        self.0.read(buffer)
    }
    fn set_read_timeout(&mut self, wait: std::time::Duration) -> std::io::Result<()> {
        self.0.sock.set_read_timeout(Some(wait))
    }
    fn exporter(&self) -> crate::sync_api::Result<[u8; 32]> {
        use crate::sync_api::Error as SyncError;
        if self.0.conn.protocol_version() != Some(rustls::ProtocolVersion::TLSv1_3) {
            return Err(SyncError::Trust);
        }
        let exported = self
            .0
            .conn
            .export_keying_material([0u8; 32], b"EXPORTER-Channel-Binding", Some(&[]))
            .map_err(|_| SyncError::Trust)?;
        if exported == [0; 32] {
            return Err(SyncError::Trust);
        }
        Ok(exported)
    }
}

fn production_store(
    store: &crate::storage::capture_store::CaptureStore,
) -> crate::sync_api::Result<Box<dyn crate::sync_api::SyncStore + '_>> {
    crate::storage::sync_store::CandidateSyncStore::production(store)
        .map(|s| Box::new(s) as Box<dyn crate::sync_api::SyncStore + '_>)
}

/// Whether a key belongs to an enabled device of this device's group, other than this device.
fn paired_peer(runtime: &Arc<NativeRuntime>) -> Allow {
    let runtime = runtime.clone();
    Arc::new(move |key| {
        group_members(runtime.store())
            .map(|members| members.iter().any(|m| !m.local && m.key == *key))
            .unwrap_or(false)
    })
}

// ---- the listener ------------------------------------------------------------------------------

/// A running listener. Dropping it stops it.
pub(crate) struct LinkHost {
    cancel: Arc<Notify>,
    port: u16,
}
impl LinkHost {
    /// Starts listening on `port` (0 picks a free one). Fails if the port cannot be bound.
    pub fn start(runtime: Arc<NativeRuntime>, peers: Arc<PeerBook>, port: u16) -> Result<Self> {
        Self::start_with(runtime, peers, port, production_store)
    }
    /// As `start`, with the store that sync sessions on this listener use.
    pub(crate) fn start_with(
        runtime: Arc<NativeRuntime>,
        peers: Arc<PeerBook>,
        port: u16,
        factory: StoreFactory,
    ) -> Result<Self> {
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, port))
            .and_then(|l| l.set_nonblocking(true).map(|_| l))
            .map_err(|_| E::State)?;
        let port = listener.local_addr().map_err(|_| E::State)?.port();
        let cancel = Arc::new(Notify::new());
        let stop = cancel.clone();
        std::thread::Builder::new()
            .name("arthur-link-host".into())
            .spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(serve(runtime, peers, listener, stop, factory));
                }
            })
            .map_err(|_| E::State)?;
        Ok(Self { cancel, port })
    }
    pub fn port(&self) -> u16 {
        self.port
    }
}
impl Drop for LinkHost {
    fn drop(&mut self) {
        self.cancel.notify_one();
    }
}

async fn serve(
    runtime: Arc<NativeRuntime>,
    peers: Arc<PeerBook>,
    listener: std::net::TcpListener,
    cancel: Arc<Notify>,
    factory: StoreFactory,
) {
    let Ok(listener) = TcpListener::from_std(listener) else {
        return;
    };
    let open = Arc::new(AtomicUsize::new(0));
    loop {
        let (socket, from) = match race(cancel.notified(), listener.accept()).await {
            Race::First(()) => break,
            Race::Second(Ok(accepted)) => accepted,
            Race::Second(Err(_)) => continue,
        };
        if !local_network(from.ip()) || open.load(Ordering::SeqCst) >= MAX_OPEN {
            continue;
        }
        open.fetch_add(1, Ordering::SeqCst);
        let (runtime, peers, open) = (runtime.clone(), peers.clone(), open.clone());
        tokio::spawn(async move {
            let _ = answer(&runtime, &peers, socket, from.ip(), factory).await;
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// One connection: the handshake lets in only paired devices; then one ping gets one pong.
async fn answer(
    runtime: &Arc<NativeRuntime>,
    peers: &PeerBook,
    socket: TcpStream,
    from: IpAddr,
    factory: StoreFactory,
) -> Result<()> {
    let me = OwnedDeviceIdentity::reopen(runtime.store())?;
    let key = OwnedTlsKey::production(
        runtime.clone(),
        me.public_identity()?,
        CertificateRole::Server,
    )?;
    let acceptor = tokio_rustls::TlsAcceptor::from(server_config_for(
        key,
        Some(paired_peer(runtime)),
        LINK_ALPN,
    )?);
    let stream = timeout(HANDSHAKE_WAIT, acceptor.accept(socket))
        .await
        .map_err(|_| E::Expired)?
        .map_err(|_| E::Trust)?;
    let client = peer_key(stream.get_ref().1)?;
    let mut wire = Frames {
        stream,
        wait: PEER_WAIT,
    };
    let frame = wire.recv().await?;
    if let Some(rest) = frame.strip_prefix(&SYNC_HELLO[..]) {
        // A sync session: the rest of it is blocking, on its own thread.
        let session = uuid::Uuid::from_slice(rest).map_err(|_| E::Invalid)?;
        let (tcp, connection) = wire.stream.into_inner();
        let tcp = tcp.into_std().map_err(|_| E::State)?;
        tcp.set_nonblocking(false).map_err(|_| E::State)?;
        let owner = runtime.clone();
        let who = client.clone();
        let finished =
            tokio::task::spawn_blocking(move || -> crate::sync_api::Result<SyncReport> {
                let store = factory(owner.store())?;
                peer_sync::serve_blocking(
                    owner.store(),
                    &*store,
                    Box::new(TlsChannel(rustls::StreamOwned::new(connection, tcp))),
                    &who,
                    session,
                )
            })
            .await;
        peers.record(&fingerprint(&client), None, Some(from));
        return match finished {
            Ok(Ok(_)) => {
                peers.record_synced(&fingerprint(&client), &crate::sync_peers::now_rfc3339());
                Ok(())
            }
            _ => Err(E::State),
        };
    }
    let nonce = frame.strip_prefix(&PING[..]).ok_or(E::Invalid)?;
    if nonce.len() != 16 {
        return Err(E::Invalid);
    }
    let mut reply = PONG.to_vec();
    reply.extend_from_slice(nonce);
    wire.send(reply).await?;
    // Seeing a paired device connect is the best news about where it is.
    peers.record(&fingerprint(&client), None, Some(from));
    Ok(())
}

// ---- a sync session ----------------------------------------------------------------------------

/// Dials a paired device and runs one sync session with it (blocking). The server key is pinned to
/// `peer`, a member of this device's group.
pub(crate) fn sync_with(
    runtime: &Arc<NativeRuntime>,
    store: &dyn crate::sync_api::SyncStore,
    peer: &PublicIdentity,
    address: SocketAddr,
) -> crate::sync_api::Result<SyncReport> {
    use crate::sync_api::Error as SyncError;
    let me = OwnedDeviceIdentity::reopen(runtime.store()).map_err(|_| SyncError::Trust)?;
    let mine = me.public_identity().map_err(|_| SyncError::Trust)?;
    let key = OwnedTlsKey::production(runtime.clone(), mine, CertificateRole::Client)
        .map_err(|_| SyncError::Trust)?;
    let config = client_config_for(key, peer, LINK_ALPN).map_err(|_| SyncError::Trust)?;
    let name = ServerName::try_from("arthur.invalid").map_err(|_| SyncError::Trust)?;
    let mut connection =
        rustls::ClientConnection::new(config, name).map_err(|_| SyncError::Trust)?;
    let mut socket = std::net::TcpStream::connect_timeout(&address, CONNECT_WAIT)
        .map_err(|_| SyncError::Disconnected)?;
    socket
        .set_read_timeout(Some(HANDSHAKE_WAIT))
        .and_then(|_| socket.set_write_timeout(Some(HANDSHAKE_WAIT)))
        .map_err(|_| SyncError::Disconnected)?;
    while connection.is_handshaking() {
        // A pin that does not match, or a server that does not know this key, ends here.
        connection
            .complete_io(&mut socket)
            .map_err(|_| SyncError::Trust)?;
    }
    peer_sync::dial_blocking(
        runtime.store(),
        store,
        Box::new(TlsChannel(rustls::StreamOwned::new(connection, socket))),
        peer,
    )
}

// ---- the connection test -----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TestFailure {
    /// No address is known for that device yet.
    NoAddress,
    /// Nothing answered at its address.
    Unreachable,
    /// Something answered but it is not that paired device.
    NotTrusted,
    /// It connected but did not answer in time.
    Timeout,
    /// That fingerprint is not a paired device of this group.
    NotPaired,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TestResult {
    Ok { millis: u64 },
    Failed(TestFailure),
}

/// Connects to the paired device with `fingerprint`, at its last known address and `port`, and
/// checks that it answers as that device.
pub(crate) async fn test(
    runtime: &Arc<NativeRuntime>,
    peers: &PeerBook,
    fingerprint_text: &str,
    port: u16,
) -> TestResult {
    match try_test(runtime, peers, fingerprint_text, port).await {
        Ok(millis) => TestResult::Ok { millis },
        Err(failure) => TestResult::Failed(failure),
    }
}

async fn try_test(
    runtime: &Arc<NativeRuntime>,
    peers: &PeerBook,
    fingerprint_text: &str,
    port: u16,
) -> std::result::Result<u64, TestFailure> {
    let wanted = crate::sync_peers::key_of(fingerprint_text);
    let target = group_members(runtime.store())
        .map_err(|_| TestFailure::Other)?
        .into_iter()
        .find(|m| !m.local && crate::sync_peers::key_of(&fingerprint(&m.key)) == wanted)
        .ok_or(TestFailure::NotPaired)?;
    let address = peers
        .get(&wanted)
        .and_then(|p| p.address)
        .filter(|ip| local_network(*ip))
        .ok_or(TestFailure::NoAddress)?;
    let started = Instant::now();
    let me = OwnedDeviceIdentity::reopen(runtime.store()).map_err(|_| TestFailure::Other)?;
    let mine = me.public_identity().map_err(|_| TestFailure::Other)?;
    let key = OwnedTlsKey::production(runtime.clone(), mine, CertificateRole::Client)
        .map_err(|_| TestFailure::Other)?;
    let connector = tokio_rustls::TlsConnector::from(
        client_config_for(key, &target.key, LINK_ALPN).map_err(|_| TestFailure::Other)?,
    );
    let socket = timeout(
        CONNECT_WAIT,
        TcpStream::connect(SocketAddr::new(address, port)),
    )
    .await
    .map_err(|_| TestFailure::Unreachable)?
    .map_err(|_| TestFailure::Unreachable)?;
    let server = ServerName::try_from("arthur.invalid").map_err(|_| TestFailure::Other)?;
    let stream = timeout(HANDSHAKE_WAIT, connector.connect(server, socket))
        .await
        .map_err(|_| TestFailure::Timeout)?
        // The key did not match the paired device, or the other side refused ours.
        .map_err(|_| TestFailure::NotTrusted)?;
    // The pinned handshake already proved the key; read it back as a last check.
    let served = peer_key(stream.get_ref().1).map_err(|_| TestFailure::NotTrusted)?;
    if served != target.key {
        return Err(TestFailure::NotTrusted);
    }
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| TestFailure::Other)?;
    let mut ping = PING.to_vec();
    ping.extend_from_slice(&nonce);
    let mut wire = Frames {
        stream,
        wait: PEER_WAIT,
    };
    wire.send(ping).await.map_err(|_| TestFailure::Timeout)?;
    let reply = wire.recv().await.map_err(|_| TestFailure::Timeout)?;
    let echoed = reply
        .strip_prefix(&PONG[..])
        .ok_or(TestFailure::NotTrusted)?;
    if echoed != nonce {
        return Err(TestFailure::NotTrusted);
    }
    Ok(started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64)
}
