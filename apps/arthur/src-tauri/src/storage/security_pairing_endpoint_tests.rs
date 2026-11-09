//! The pairing endpoint over a real loopback TCP socket and a real TLS 1.3 session, with two real
//! device identities (Windows CNG or Android Keystore).
#![cfg(any(windows, target_os = "android"))]
use super::{
    enrollment_store::NetworkRegistry,
    pairing_ceremony::{Approver, IssuerOutcome, JoinerOutcome, PendingDevice},
    pairing_endpoint::{join, HostOutcome, PairingHost},
    security_tls_tests::Fixture,
};
use crate::async_util::BoxFuture;
use crate::native_security::{enrollment::PairingSecret, pairing_qr::Invitation};
use crate::sync_api::security::{Result, SecurityError as E};
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::io::AsyncWriteExt;

struct Person(bool);
impl Approver for Person {
    fn decide<'a>(&'a self, _: PendingDevice) -> BoxFuture<'a, bool> {
        let answer = self.0;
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
fn loopback() -> Vec<IpAddr> {
    vec![IpAddr::from([127, 0, 0, 1])]
}
fn count(f: &Fixture, query: &str) -> i64 {
    f.owner().store().query_i64_for_test(query)
}
fn text(f: &Fixture, query: &str) -> String {
    f.owner().store().query_text_for_test(query)
}
fn host(a: &Fixture, approve: bool) -> Result<(PairingHost, Invitation)> {
    PairingHost::start(a.owner(), Arc::new(Person(approve)), &loopback())
}
fn again(invitation: &Invitation) -> Result<Invitation> {
    Invitation::decode(&invitation.encode()?)
}
fn dial(b: &Fixture, invitation: &Invitation) -> Result<JoinerOutcome> {
    let runtime = b.owner();
    tauri::async_runtime::block_on(join(&runtime, invitation, "Pixel phone"))
}
fn port_is_closed(invitation: &Invitation) -> bool {
    std::net::TcpStream::connect_timeout(&invitation.hints[0], Duration::from_secs(2)).is_err()
}
fn wait_for(host: &PairingHost) -> Option<HostOutcome> {
    for _ in 0..100 {
        if let Some(outcome) = host.outcome() {
            return Some(outcome);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

pub(crate) fn two_devices_pair_over_real_tls_and_only_the_admin_can_invite() -> Result<()> {
    let a = Fixture::new()?;
    let b = Fixture::new()?;
    let (hosted, invitation) = host(&a, true)?;
    require(invitation.hints.len() == 1 && invitation.hints[0].ip().is_loopback())?;
    let joined = dial(&b, &again(&invitation)?)?;
    require(joined == JoinerOutcome::Paired)?;
    require(hosted.finish() == HostOutcome::Paired)?;
    // The socket is closed, both devices are members, the secret is gone.
    require(port_is_closed(&invitation))?;
    require(count(&a, "SELECT count(*) FROM e_members") == 2)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 2)?;
    require(text(&a, "SELECT state FROM e_enrollments") == "received")?;
    // The new device is not the admin: it cannot host an invitation of its own.
    require(matches!(host(&b, true), Err(E::Trust)))?;
    // The finished invitation cannot be used again, and no listener is left to dial.
    let c = Fixture::new()?;
    require(dial(&c, &again(&invitation)?).is_err())?;
    require(count(&c, "SELECT count(*) FROM e_members") == 0)
}

pub(crate) fn a_refusal_ends_the_invitation() -> Result<()> {
    let a = Fixture::new()?;
    let b = Fixture::new()?;
    let (hosted, invitation) = host(&a, false)?;
    require(dial(&b, &invitation)? == JoinerOutcome::Rejected)?;
    require(hosted.finish() == HostOutcome::Rejected)?;
    require(port_is_closed(&invitation))?;
    require(count(&a, "SELECT count(*) FROM e_members") == 1)?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)?;
    require(text(&a, "SELECT state FROM e_enrollments") == "cancelled")
}

pub(crate) fn a_wrong_secret_garbage_and_a_wrong_server_do_not_stop_the_invitation() -> Result<()> {
    let a = Fixture::new()?;
    let b = Fixture::new()?;
    let stranger = Fixture::new()?;
    let (hosted, invitation) = host(&a, true)?;
    // Someone who connects and sends junk (or nothing), then goes away.
    for junk in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0u8; 64][..], &[][..]] {
        tauri::async_runtime::block_on(async {
            let mut socket = tokio::net::TcpStream::connect(invitation.hints[0])
                .await
                .map_err(|_| E::State)?;
            let _ = socket.write_all(junk).await;
            drop(socket);
            Ok::<(), E>(())
        })?;
    }
    // A device with the wrong secret: refused, one attempt spent, nothing granted.
    let mut wrong = again(&invitation)?;
    wrong.secret = PairingSecret::generate()?;
    require(dial(&b, &wrong).is_err())?;
    require(count(&a, "SELECT attempts FROM e_abuse") == 1)?;
    require(count(&a, "SELECT count(*) FROM e_members") == 1)?;
    // A QR code that names a different issuer than the one listening: the new device refuses at the
    // TLS handshake, before it sends anything the issuer could count.
    let mut elsewhere = again(&invitation)?;
    elsewhere.issuer = stranger.public.clone();
    elsewhere.admin = elsewhere.issuer.device_id();
    require(matches!(dial(&b, &elsewhere), Err(E::Trust)))?;
    require(count(&a, "SELECT attempts FROM e_abuse") == 1)?;
    // All of that left the invitation alive: the right device still pairs.
    require(hosted.outcome().is_none())?;
    require(dial(&b, &again(&invitation)?)? == JoinerOutcome::Paired)?;
    require(hosted.finish() == HostOutcome::Paired)
}

pub(crate) fn cancelling_closes_the_socket_and_erases_the_secret() -> Result<()> {
    let a = Fixture::new()?;
    let b = Fixture::new()?;
    let (hosted, invitation) = host(&a, true)?;
    hosted.cancel();
    require(wait_for(&hosted) == Some(HostOutcome::Cancelled))?;
    require(port_is_closed(&invitation))?;
    require(text(&a, "SELECT state FROM e_enrollments") == "cancelled")?;
    require(dial(&b, &invitation).is_err())?;
    require(count(&b, "SELECT count(*) FROM e_members") == 0)?;
    // Hosting again issues a new invitation: a revoked or cancelled QR code is gone for good.
    let (second, fresh) = host(&a, true)?;
    require(fresh.enrollment != invitation.enrollment)?;
    drop(second);
    Ok(())
}

pub(crate) fn the_listener_closes_when_the_time_is_up() -> Result<()> {
    let a = Fixture::new()?;
    let registry_owner = a.owner();
    let (hosted, invitation) = PairingHost::start_for(
        a.owner(),
        Arc::new(Person(true)),
        &loopback(),
        Duration::from_millis(600),
    )?;
    require(wait_for(&hosted) == Some(HostOutcome::Expired))?;
    require(port_is_closed(&invitation))?;
    require(text(&a, "SELECT state FROM e_enrollments") == "cancelled")?;
    require(
        NetworkRegistry::candidate(registry_owner.store())?
            .root()
            .is_ok(),
    )
}

pub(crate) fn only_local_network_addresses_go_into_the_code() -> Result<()> {
    let a = Fixture::new()?;
    let public: Vec<IpAddr> = vec![IpAddr::from([8, 8, 8, 8])];
    require(PairingHost::start(a.owner(), Arc::new(Person(true)), &public).is_err())?;
    require(PairingHost::start(a.owner(), Arc::new(Person(true)), &[]).is_err())?;
    // Nothing was issued by the refused calls.
    require(count(&a, "SELECT count(*) FROM e_enrollments") == 0)?;
    let _ = IssuerOutcome::Rejected;
    Ok(())
}

#[test]
fn two_devices_pair_over_real_tls_and_only_the_admin_can_invite_test() {
    two_devices_pair_over_real_tls_and_only_the_admin_can_invite().unwrap();
}
#[test]
fn a_refusal_ends_the_invitation_test() {
    a_refusal_ends_the_invitation().unwrap();
}
#[test]
fn a_wrong_secret_garbage_and_a_wrong_server_do_not_stop_the_invitation_test() {
    a_wrong_secret_garbage_and_a_wrong_server_do_not_stop_the_invitation().unwrap();
}
#[test]
fn cancelling_closes_the_socket_and_erases_the_secret_test() {
    cancelling_closes_the_socket_and_erases_the_secret().unwrap();
}
#[test]
fn the_listener_closes_when_the_time_is_up_test() {
    the_listener_closes_when_the_time_is_up().unwrap();
}
#[test]
fn only_local_network_addresses_go_into_the_code_test() {
    only_local_network_addresses_go_into_the_code().unwrap();
}
