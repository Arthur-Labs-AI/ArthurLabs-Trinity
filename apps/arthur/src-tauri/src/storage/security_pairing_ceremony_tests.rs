//! The pairing ceremony between two real device identities (Windows CNG or Android Keystore), over
//! an in-process wire. The TLS facts come from the lab channel, which runs a real rustls 1.3 session
//! with raw public keys and a real exporter; only the byte transport is simulated.
#![cfg(any(windows, target_os = "android"))]
use super::{
    device_identity_store::OwnedDeviceIdentity,
    enrollment_store::{NetworkRegistry, ENROLLMENT_LIFETIME},
    pairing_ceremony::*,
    security_tls_tests::Fixture,
};
use crate::async_util::BoxFuture;
use crate::native_security::{
    composition::SessionFacts,
    enrollment::{Challenge, PairingSecret},
    identity::DeviceIdentityStore,
    native_io_lab::both,
    pairing_qr::Invitation,
    tls::CertificateRole,
    tls_lab,
};
use crate::sync_api::security::{Result, SecurityError as E};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use uuid::Uuid;

struct Duplex {
    tx: UnboundedSender<Vec<u8>>,
    rx: UnboundedReceiver<Vec<u8>>,
}
fn duplex() -> (Duplex, Duplex) {
    let (a_tx, b_rx) = unbounded_channel();
    let (b_tx, a_rx) = unbounded_channel();
    (Duplex { tx: a_tx, rx: a_rx }, Duplex { tx: b_tx, rx: b_rx })
}
impl Wire for Duplex {
    fn send<'a>(&'a mut self, frame: Vec<u8>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { self.tx.send(frame).map_err(|_| E::State) })
    }
    fn recv<'a>(&'a mut self) -> BoxFuture<'a, Result<Vec<u8>>> {
        Box::pin(async move { self.rx.recv().await.ok_or(E::State) })
    }
}

/// Answers at once and remembers what the person was shown.
struct Person {
    approve: bool,
    saw: std::sync::Mutex<Option<(String, String)>>,
}
impl Person {
    fn new(approve: bool) -> Self {
        Self {
            approve,
            saw: std::sync::Mutex::new(None),
        }
    }
}
impl Approver for Person {
    fn decide<'a>(&'a self, pending: PendingDevice) -> BoxFuture<'a, bool> {
        *self.saw.lock().unwrap() = Some((pending.name, pending.fingerprint));
        let answer = self.approve;
        Box::pin(async move { answer })
    }
}

fn require(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(E::State)
    }
}
fn count(f: &Fixture, query: &str) -> i64 {
    f.owner().store().query_i64_for_test(query)
}
fn text(f: &Fixture, query: &str) -> String {
    f.owner().store().query_text_for_test(query)
}
fn facts(server: &Fixture, client: &Fixture) -> Result<SessionFacts> {
    let channel = tls_lab::pair(
        server.key(CertificateRole::Server)?,
        client.key(CertificateRole::Client)?,
    )?;
    Ok(SessionFacts {
        server: channel.server().clone(),
        client: channel.client().clone(),
        exporter: *channel.exporter(),
    })
}

/// An admin device with a network and one live invitation at monotonic second 10.
struct Issuer {
    device: Fixture,
    challenge: Challenge,
    invitation: Invitation,
}
fn issuer() -> Result<Issuer> {
    let device = Fixture::new()?;
    let runtime = device.owner();
    let registry = NetworkRegistry::candidate(runtime.store())?;
    let admin = OwnedDeviceIdentity::reopen(runtime.store())?;
    let root = registry.create_network(&admin)?;
    let boot = registry.startup()?;
    let challenge = registry.issue(boot, 10)?;
    // What the QR code carries, round-tripped through its text form like a real scan.
    let shown = Invitation::issue(&challenge, root.network, admin.public_identity()?, vec![])?;
    let invitation = Invitation::decode(&shown.encode()?)?;
    Ok(Issuer {
        device,
        challenge,
        invitation,
    })
}

/// Runs one whole ceremony. `now` is the issuer's monotonic clock.
fn ceremony(
    issuer: &mut Issuer,
    joiner: &Fixture,
    invitation: &Invitation,
    person: &dyn Approver,
    now: &dyn Fn() -> u64,
    session: &SessionFacts,
) -> (Result<IssuerOutcome>, Result<JoinerOutcome>) {
    let issuer_runtime = issuer.device.owner();
    let registry = NetworkRegistry::candidate(issuer_runtime.store()).unwrap();
    let admin = OwnedDeviceIdentity::reopen(issuer_runtime.store()).unwrap();
    let owner = joiner.owner();
    let me = OwnedDeviceIdentity::reopen(owner.store()).unwrap();
    let (mut at_issuer, mut at_joiner) = duplex();
    tauri::async_runtime::block_on(async {
        both(
            run_issuer(
                &mut at_issuer,
                session,
                &registry,
                &admin,
                &mut issuer.challenge,
                person,
                now,
            ),
            run_joiner(
                &mut at_joiner,
                session,
                invitation,
                &me,
                "Pixel phone",
                owner.store(),
            ),
        )
        .await
    })
}

pub(crate) fn a_device_pairs_with_the_admin_and_the_grant_is_received() -> Result<()> {
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let person = Person::new(true);
    let invitation = Invitation::decode(&a.invitation.encode()?)?;
    let (issued, joined) = ceremony(&mut a, &b, &invitation, &person, &|| 20, &session);
    require(issued == Ok(IssuerOutcome::Approved { received: true }))?;
    require(joined == Ok(JoinerOutcome::Paired))?;
    // The person saw the new device's own name and the fingerprint of its key.
    require(*person.saw.lock().unwrap() == Some(("Pixel phone".into(), fingerprint(&b.public))))?;
    // Both devices now hold the same network, with both devices as members.
    require(count(&a.device, "SELECT count(*) FROM e_members") == 2)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 2)?;
    let (ra, rb) = (
        NetworkRegistry::candidate(a.device.owner().store())?.root()?,
        NetworkRegistry::candidate(b.owner().store())?.root()?,
    );
    require(ra.network == rb.network && ra.digest == rb.digest)?;
    // The grant was received, the secret is gone and exactly one attempt was spent.
    require(text(&a.device, "SELECT state FROM e_enrollments") == "received")?;
    require(a.challenge.code.is_none())?;
    require(count(&a.device, "SELECT attempts FROM e_abuse") == 1)?;
    // The invitation is one-use: another device cannot reuse it.
    let c = Fixture::new()?;
    let session_c = facts(&a.device, &c)?;
    let (again, stranger) = ceremony(
        &mut a,
        &c,
        &invitation,
        &Person::new(true),
        &|| 21,
        &session_c,
    );
    require(again.is_err() && stranger.is_err())?;
    require(count(&a.device, "SELECT count(*) FROM e_members") == 2)?;
    require(count(&c, "SELECT count(*) FROM e_members") == 0)
}

pub(crate) fn a_person_can_refuse_and_nothing_is_granted() -> Result<()> {
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let invitation = Invitation::decode(&a.invitation.encode()?)?;
    let (issued, joined) = ceremony(
        &mut a,
        &b,
        &invitation,
        &Person::new(false),
        &|| 20,
        &session,
    );
    require(issued == Ok(IssuerOutcome::Rejected))?;
    require(joined == Ok(JoinerOutcome::Rejected))?;
    require(count(&a.device, "SELECT count(*) FROM e_members") == 1)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)?;
    require(
        NetworkRegistry::candidate(b.owner().store())?
            .root()
            .is_err(),
    )?;
    require(text(&a.device, "SELECT state FROM e_enrollments") == "cancelled")?;
    require(a.challenge.code.is_none())?;
    // The rejected invitation cannot be tried again.
    let (again, _) = ceremony(
        &mut a,
        &b,
        &invitation,
        &Person::new(true),
        &|| 21,
        &session,
    );
    require(again.is_err())
}

pub(crate) fn a_wrong_secret_is_refused_and_spends_an_attempt() -> Result<()> {
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let mut invitation = Invitation::decode(&a.invitation.encode()?)?;
    invitation.secret = PairingSecret::generate()?;
    let person = Person::new(true);
    let (issued, joined) = ceremony(&mut a, &b, &invitation, &person, &|| 20, &session);
    require(issued == Err(E::Trust) && joined == Err(E::Trust))?;
    require(person.saw.lock().unwrap().is_none())?;
    require(count(&a.device, "SELECT attempts FROM e_abuse") == 1)?;
    require(count(&a.device, "SELECT count(*) FROM e_members") == 1)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)?;
    // The right secret still works afterwards (four attempts remain).
    let right = Invitation::decode(&a.invitation.encode()?)?;
    let (issued, joined) = ceremony(&mut a, &b, &right, &person, &|| 21, &session);
    require(issued == Ok(IssuerOutcome::Approved { received: true }))?;
    require(joined == Ok(JoinerOutcome::Paired))
}

pub(crate) fn a_device_that_is_not_the_inviting_admin_is_not_answered() -> Result<()> {
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let impostor = Fixture::new()?;
    // The TLS server is a different device than the one in the QR code.
    let session = facts(&impostor, &b)?;
    let invitation = Invitation::decode(&a.invitation.encode()?)?;
    let owner = b.owner();
    let me = OwnedDeviceIdentity::reopen(owner.store())?;
    let (mut at_joiner, mut at_server) = duplex();
    let joined = tauri::async_runtime::block_on(run_joiner(
        &mut at_joiner,
        &session,
        &invitation,
        &me,
        "Pixel phone",
        owner.store(),
    ));
    require(joined == Err(E::Trust))?;
    // Nothing was sent to the impostor: not even the hello.
    require(at_server.rx.try_recv().is_err())?;
    require(count(&a.device, "SELECT attempts FROM e_abuse") == 0)?;
    let _ = &mut a;
    Ok(())
}

pub(crate) fn garbage_and_other_enrollments_spend_nothing() -> Result<()> {
    let a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let a_runtime = a.device.owner();
    let registry = NetworkRegistry::candidate(a_runtime.store())?;
    let admin = OwnedDeviceIdentity::reopen(a_runtime.store())?;
    let mut challenge = a.challenge;
    let person = Person::new(true);
    for frame in [
        b"".to_vec(),
        b"{".to_vec(),
        br#"{"t":"hello"}"#.to_vec(),
        br#"{"t":"proof","tag":[0]}"#.to_vec(),
        br#"{"t":"nonsense"}"#.to_vec(),
        vec![b' '; MAX_FRAME + 1],
    ] {
        let (mut at_issuer, mut at_peer) = duplex();
        at_peer.tx.send(frame).map_err(|_| E::State)?;
        let result = tauri::async_runtime::block_on(run_issuer(
            &mut at_issuer,
            &session,
            &registry,
            &admin,
            &mut challenge,
            &person,
            &|| 20,
        ));
        require(result.is_err())?;
    }
    require(count(&a.device, "SELECT attempts FROM e_abuse") == 0)?;
    require(challenge.code.is_some())?;
    // A hello for a different enrollment is refused before any attempt is spent.
    let mut other = Invitation::decode(&a.invitation.encode()?)?;
    other.enrollment = Uuid::new_v4();
    let mut issuer_again = Issuer {
        device: a.device,
        challenge,
        invitation: Invitation::decode(&other.encode()?)?,
    };
    let (issued, joined) = ceremony(&mut issuer_again, &b, &other, &person, &|| 20, &session);
    require(issued == Err(E::Invalid) && joined == Err(E::Invalid))?;
    require(count(&issuer_again.device, "SELECT attempts FROM e_abuse") == 0)
}

pub(crate) fn the_invitation_lives_five_minutes_on_the_issuers_clock() -> Result<()> {
    require(ENROLLMENT_LIFETIME == 300)?;
    // Issued at second 10: still valid at 309, over at 310 (and an expired one spends nothing).
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let invitation = Invitation::decode(&a.invitation.encode()?)?;
    let (issued, joined) = ceremony(
        &mut a,
        &b,
        &invitation,
        &Person::new(true),
        &|| 310,
        &session,
    );
    require(issued == Err(E::Expired) && joined.is_err())?;
    require(count(&a.device, "SELECT count(*) FROM e_members") == 1)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)?;
    let mut late = issuer()?;
    let session = facts(&late.device, &b)?;
    let invitation = Invitation::decode(&late.invitation.encode()?)?;
    let (issued, joined) = ceremony(
        &mut late,
        &b,
        &invitation,
        &Person::new(true),
        &|| 309,
        &session,
    );
    require(issued == Ok(IssuerOutcome::Approved { received: true }))?;
    require(joined == Ok(JoinerOutcome::Paired))
}

/// A person who answers only after the invitation ran out: nothing is granted.
pub(crate) fn a_decision_that_runs_past_the_lifetime_grants_nothing() -> Result<()> {
    struct Late<'c>(&'c AtomicU64);
    impl Approver for Late<'_> {
        fn decide<'a>(&'a self, _: PendingDevice) -> BoxFuture<'a, bool> {
            self.0.store(400, Ordering::SeqCst);
            Box::pin(async { true })
        }
    }
    let mut a = issuer()?;
    let b = Fixture::new()?;
    let session = facts(&a.device, &b)?;
    let invitation = Invitation::decode(&a.invitation.encode()?)?;
    let clock = AtomicU64::new(20);
    let (issued, joined) = ceremony(
        &mut a,
        &b,
        &invitation,
        &Late(&clock),
        &|| clock.load(Ordering::SeqCst),
        &session,
    );
    require(issued.is_err() && joined.is_err())?;
    require(count(&a.device, "SELECT count(*) FROM e_members") == 1)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)
}

#[test]
fn a_device_pairs_with_the_admin_and_the_grant_is_received_test() {
    a_device_pairs_with_the_admin_and_the_grant_is_received().unwrap();
}
#[test]
fn a_person_can_refuse_and_nothing_is_granted_test() {
    a_person_can_refuse_and_nothing_is_granted().unwrap();
}
#[test]
fn a_wrong_secret_is_refused_and_spends_an_attempt_test() {
    a_wrong_secret_is_refused_and_spends_an_attempt().unwrap();
}
#[test]
fn a_device_that_is_not_the_inviting_admin_is_not_answered_test() {
    a_device_that_is_not_the_inviting_admin_is_not_answered().unwrap();
}
#[test]
fn garbage_and_other_enrollments_spend_nothing_test() {
    garbage_and_other_enrollments_spend_nothing().unwrap();
}
#[test]
fn the_invitation_lives_five_minutes_on_the_issuers_clock_test() {
    the_invitation_lives_five_minutes_on_the_issuers_clock().unwrap();
}
#[test]
fn a_decision_that_runs_past_the_lifetime_grants_nothing_test() {
    a_decision_that_runs_past_the_lifetime_grants_nothing().unwrap();
}
