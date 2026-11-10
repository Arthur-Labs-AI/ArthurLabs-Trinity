//! One sync session between two paired devices: the existing engine run over a live TLS 1.3 link.
//!
//! This lives in `runtime` because it composes the storage side (the signed registry, the device key)
//! with the sync side (the engine, the trust value); neither layer may import the other.
//!
//! The link is the one in `storage/peer_link.rs` (raw public keys, the peer key must be a member of this
//! device's signed group). Here the engine's messages cross it as length-prefixed JSON frames. Before the
//! engine starts, both sides send an exporter-bound `Binding` (the session hello plus the TLS exporter
//! value) and each checks the other's: that is what ties the engine's session to this exact TLS session.
//! The trust for the session is then built from the signed registry and that proof.
//!
//! The session is blocking and runs on the caller's thread: the stream has a short read timeout, so the
//! engine's `receive()` is a poll. A session ends when both sides say they are idle (a control frame sent
//! after a quiet moment, withdrawn if more work arrives), so neither side stops while the other still has
//! something to send. A session that is cut short is simply run again: the engine resumes and never
//! duplicates.
use crate::native_security::identity::{DeviceIdentityStore, PublicIdentity};
use crate::storage::{
    capture_store::CaptureStore, device_identity_store::OwnedDeviceIdentity,
    enrollment_store::NetworkRegistry, pairing_endpoint::now,
};
use crate::sync::{trust::RegistryTrust, SyncEngine};
use crate::sync_api::trust::TrustVerifier;
use crate::sync_api::{
    AuthenticatedTransport, Cancellation, Error, Message, Payload, PeerHello, Result, SyncClock,
    SyncStatus, SyncStore, CHUNK,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use uuid::Uuid;

/// The first frame of a sync session, sent by the dialer in place of a ping.
pub(crate) const SYNC_HELLO: &[u8; 16] = b"ARTHUR-SYNC-HLO1";
/// "I have nothing more to send for now." Not JSON, so it can never be mistaken for an engine message.
const IDLE: &[u8; 12] = b"ARTHUR-IDLE1";
/// One frame (an engine message as JSON) is at most this long.
const MAX_SYNC_FRAME: usize = 4 * 1024 * 1024;
/// How long one `receive()` waits for bytes before reporting "nothing yet".
const POLL: Duration = Duration::from_millis(20);
/// A side says it is idle after this many quiet rounds in a row.
const QUIET_BEFORE_IDLE: u32 = 5;
/// No session runs longer than this.
const MAX_SESSION: Duration = Duration::from_secs(300);
/// The handshake and binding exchange must finish within this.
const SETUP_WAIT: Duration = Duration::from_secs(15);

/// The encrypted byte stream of a session, whichever side of the TLS handshake this device was.
pub(crate) trait SyncChannel: Send {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize>;
    fn set_read_timeout(&mut self, wait: Duration) -> io::Result<()>;
    /// The TLS exporter value both sides share; fails unless this is TLS 1.3.
    fn exporter(&self) -> Result<[u8; 32]>;
}

/// How a listener builds the store the sync engine reads and writes. Production refuses until the import
/// ledger is part of the schema; tests pass the synthetic one.
pub(crate) type StoreFactory = for<'a> fn(&'a CaptureStore) -> Result<Box<dyn SyncStore + 'a>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    hello: PeerHello,
    exporter: [u8; 32],
}

/// What a finished session says, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SyncReport {
    pub status: SyncStatus,
    pub needs_attention: bool,
}

struct MonotonicClock;
impl SyncClock for MonotonicClock {
    fn now(&self) -> u64 {
        now()
    }
}

/// What the transport and the session loop tell each other.
#[derive(Default)]
struct Control {
    /// The peer's latest word is "idle".
    peer_idle: AtomicBool,
    /// The loop wants an idle frame sent.
    want_idle: AtomicBool,
    /// An idle frame is out and nothing has been sent since.
    idle_sent: AtomicBool,
}

/// Length-prefixed frames over a blocking stream with a short read timeout.
struct Link {
    channel: Box<dyn SyncChannel>,
    buffer: Vec<u8>,
}
impl Link {
    fn write_frame(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_SYNC_FRAME {
            return Err(Error::Limit);
        }
        let mut out = Vec::with_capacity(4 + bytes.len());
        out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(bytes);
        self.channel
            .write_all(&out)
            .map_err(|_| Error::Disconnected)
    }
    /// One whole frame if one has arrived; `None` if not yet.
    fn poll_frame(&mut self) -> Result<Option<Vec<u8>>> {
        let mut chunk = [0u8; 16 * 1024];
        loop {
            if let Some(frame) = self.take_frame()? {
                return Ok(Some(frame));
            }
            match self.channel.read(&mut chunk) {
                Ok(0) => return Err(Error::Disconnected),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None)
                }
                Err(_) => return Err(Error::Disconnected),
            }
        }
    }
    fn take_frame(&mut self) -> Result<Option<Vec<u8>>> {
        if self.buffer.len() < 4 {
            return Ok(None);
        }
        let length = u32::from_be_bytes([
            self.buffer[0],
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
        ]) as usize;
        if length == 0 || length > MAX_SYNC_FRAME {
            return Err(Error::Limit);
        }
        if self.buffer.len() < 4 + length {
            return Ok(None);
        }
        let frame = self.buffer[4..4 + length].to_vec();
        self.buffer.drain(..4 + length);
        Ok(Some(frame))
    }
}

/// The engine's transport: every message is checked against the session's hello both ways. Idle
/// frames are the loop's business and never reach the engine.
struct LinkTransport {
    link: Link,
    hello: PeerHello,
    control: Arc<Control>,
}
impl AuthenticatedTransport for LinkTransport {
    fn hello(&self) -> PeerHello {
        self.hello.clone()
    }
    fn send(&mut self, message: Message) -> Result<()> {
        if message.network != self.hello.network
            || message.session != self.hello.session
            || message.from != self.hello.local
            || message.to != self.hello.peer
        {
            return Err(Error::Trust);
        }
        let oversized = match &message.payload {
            Payload::Hello { profile, .. } => profile.len() > 64,
            Payload::Chunk(c) => c.bytes.len() > CHUNK,
            Payload::Request(ids) => ids.len() > 32,
            _ => false,
        };
        if oversized {
            return Err(Error::Limit);
        }
        let bytes = serde_json::to_vec(&message).map_err(|_| Error::Protocol)?;
        // Anything sent after an idle frame takes it back.
        self.control.idle_sent.store(false, Ordering::SeqCst);
        self.link.write_frame(&bytes)
    }
    fn receive(&mut self) -> Result<Option<Message>> {
        if self.control.want_idle.swap(false, Ordering::SeqCst) {
            self.link.write_frame(IDLE)?;
            self.control.idle_sent.store(true, Ordering::SeqCst);
        }
        loop {
            let Some(frame) = self.link.poll_frame()? else {
                return Ok(None);
            };
            if frame == IDLE {
                self.control.peer_idle.store(true, Ordering::SeqCst);
                continue;
            }
            let message: Message = serde_json::from_slice(&frame).map_err(|_| Error::Protocol)?;
            if message.network != self.hello.network
                || message.session != self.hello.session
                || message.from != self.hello.peer
                || message.to != self.hello.local
            {
                return Err(Error::Trust);
            }
            self.control.peer_idle.store(false, Ordering::SeqCst);
            return Ok(Some(message));
        }
    }
}

/// Both sides trade a `Binding` and check the other's: the same session, mirrored devices, the same TLS
/// exporter. Anything else is a trust failure, before any engine message.
fn bind(link: &mut Link, hello: &PeerHello) -> Result<()> {
    let exporter = link.channel.exporter()?;
    let ours = serde_json::to_vec(&Binding {
        hello: hello.clone(),
        exporter,
    })
    .map_err(|_| Error::Protocol)?;
    link.write_frame(&ours)?;
    let started = Instant::now();
    let frame = loop {
        if let Some(frame) = link.poll_frame()? {
            break frame;
        }
        if started.elapsed() > SETUP_WAIT {
            return Err(Error::Disconnected);
        }
    };
    let theirs: Binding = serde_json::from_slice(&frame).map_err(|_| Error::Trust)?;
    if theirs.exporter != exporter
        || theirs.hello.network != hello.network
        || theirs.hello.session != hello.session
        || theirs.hello.local != hello.peer
        || theirs.hello.peer != hello.local
        || theirs.hello.epoch != hello.epoch
    {
        return Err(Error::Trust);
    }
    Ok(())
}

/// The session's hello and trust, from the signed registry and the peer key the TLS session proved.
fn trust_for(
    owner: &CaptureStore,
    peer: &PublicIdentity,
    session: Uuid,
) -> Result<(PeerHello, RegistryTrust)> {
    // The import ledger follows the signed group before anything is trusted or exchanged.
    crate::storage::sync_store::align_with_group(owner)?;
    let registry = NetworkRegistry::candidate(owner).map_err(|_| Error::Trust)?;
    let me = OwnedDeviceIdentity::reopen(owner).map_err(|_| Error::Trust)?;
    let mine = me.public_identity().map_err(|_| Error::Trust)?;
    let local = mine.peer_id();
    let root = registry.root().map_err(|_| Error::Trust)?;
    let at = now();
    let binding = registry
        .binding(local, peer, at)
        .map_err(|_| Error::Trust)?;
    // The engine moves both devices' changes in a session, so the session's origins are the origins the
    // signed registry registers to this device and to the peer.
    let theirs = registry.origins_of(peer).map_err(|_| Error::Trust)?;
    let ours = registry.origins_of(&mine).map_err(|_| Error::Trust)?;
    let origins: BTreeSet<Uuid> = theirs.into_iter().chain(ours).collect();
    let hello = PeerHello {
        network: root.network,
        session,
        local,
        peer: peer.peer_id(),
        epoch: root.epoch,
    };
    let trust = RegistryTrust::paired(hello.clone(), binding, at + 3600, origins)?;
    Ok((hello, trust))
}

/// Runs the engine until both sides are idle.
fn drive(
    store: &dyn SyncStore,
    mut link: Link,
    hello: PeerHello,
    trust: &RegistryTrust,
) -> Result<SyncReport> {
    bind(&mut link, &hello)?;
    link.channel
        .set_read_timeout(POLL)
        .map_err(|_| Error::Disconnected)?;
    let control = Arc::new(Control::default());
    let cancel = Cancellation::default();
    let session_hello = hello.clone();
    let mut engine = SyncEngine::start(
        store,
        LinkTransport {
            link,
            hello,
            control: control.clone(),
        },
        trust,
        &MonotonicClock,
        &cancel,
    )?;
    let started = Instant::now();
    let mut quiet = 0u32;
    // What the engine last heard from the peer can be stale when the session ends, so the report is
    // what this device's own ledger says now.
    let report = |_: &SyncEngine<'_, dyn SyncStore, LinkTransport, MonotonicClock>| -> SyncReport {
        match trust
            .verify(&session_hello)
            .and_then(|session| store.summary(&session, &MonotonicClock, &cancel))
        {
            Ok(summary) => SyncReport {
                status: summary.status,
                needs_attention: summary.needs_attention,
            },
            Err(_) => SyncReport {
                status: SyncStatus::StorageLimited,
                needs_attention: true,
            },
        }
    };
    loop {
        if started.elapsed() > MAX_SESSION {
            return Err(Error::Limit);
        }
        let ticked = match engine.tick() {
            Ok(busy) => busy,
            // The other side may close right after it saw us idle and we saw it idle: that is the end.
            Err(Error::Disconnected)
                if control.idle_sent.load(Ordering::SeqCst)
                    && control.peer_idle.load(Ordering::SeqCst) =>
            {
                return Ok(report(&engine));
            }
            Err(e) => return Err(e),
        };
        if ticked {
            quiet = 0;
            continue;
        }
        quiet += 1;
        if quiet >= QUIET_BEFORE_IDLE && !control.idle_sent.load(Ordering::SeqCst) {
            control.want_idle.store(true, Ordering::SeqCst);
        }
        if control.idle_sent.load(Ordering::SeqCst) && control.peer_idle.load(Ordering::SeqCst) {
            return Ok(report(&engine));
        }
    }
}

/// The side that was dialled: the first frame (the session id) was already read by the listener.
pub(crate) fn serve_blocking(
    owner: &CaptureStore,
    store: &dyn SyncStore,
    mut channel: Box<dyn SyncChannel>,
    peer: &PublicIdentity,
    session: Uuid,
) -> Result<SyncReport> {
    channel
        .set_read_timeout(SETUP_WAIT)
        .map_err(|_| Error::Disconnected)?;
    let link = Link {
        channel,
        buffer: Vec::new(),
    };
    let (hello, trust) = trust_for(owner, peer, session)?;
    drive(store, link, hello, &trust)
}

/// The side that dials: it chooses the session id and sends it first.
pub(crate) fn dial_blocking(
    owner: &CaptureStore,
    store: &dyn SyncStore,
    mut channel: Box<dyn SyncChannel>,
    peer: &PublicIdentity,
) -> Result<SyncReport> {
    channel
        .set_read_timeout(SETUP_WAIT)
        .map_err(|_| Error::Disconnected)?;
    let mut link = Link {
        channel,
        buffer: Vec::new(),
    };
    let session = Uuid::new_v4();
    let mut first = SYNC_HELLO.to_vec();
    first.extend_from_slice(session.as_bytes());
    link.write_frame(&first)?;
    let (hello, trust) = trust_for(owner, peer, session)?;
    drive(store, link, hello, &trust)
}
