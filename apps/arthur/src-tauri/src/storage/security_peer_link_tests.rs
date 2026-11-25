//! The link between paired devices over a real loopback TCP socket and a real TLS 1.3 session, with
//! real device identities (Windows CNG or Android Keystore).
#![cfg(any(windows, target_os = "android"))]
use super::{
    device_identity_store::OwnedDeviceIdentity,
    enrollment_store::NetworkRegistry,
    pairing_ceremony::fingerprint,
    pairing_endpoint::{client_config_for, Frames},
    peer_link::{test, LinkHost, TestFailure, TestResult, LINK_ALPN},
    security_tls_tests::Fixture,
    tls_identity::OwnedTlsKey,
};
use crate::commands::link::{
    devices, remember, set_address, AddressProblem, LinkService, ListenState,
};
use crate::commands::pairing::{JoinPhase, JoinService, PairingPhase, PairingService};
use crate::native_security::{identity::DeviceIdentityStore, tls::CertificateRole};
use crate::sync_peers::PeerBook;
use std::{net::IpAddr, sync::Arc, time::Duration};

const LIFETIME: Duration = Duration::from_secs(300);
fn loopback() -> IpAddr {
    IpAddr::from([127, 0, 0, 1])
}
fn print(device: &Fixture) -> String {
    fingerprint(&device.public)
}
fn wait(mut done: impl FnMut() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("timed out");
}

/// Pairs `b` into `a`'s group through the services the screens use, remembering each other the way the
/// commands do. Returns (a's book, b's book).
pub(in crate::storage) fn pair(a: &Fixture, b: &Fixture) -> (Arc<PeerBook>, Arc<PeerBook>) {
    let (book_a, book_b) = (
        Arc::new(PeerBook::in_memory()),
        Arc::new(PeerBook::in_memory()),
    );
    let host = PairingService::default();
    let join = JoinService::default();
    let code = host
        .start(a.owner(), true, &[loopback()], LIFETIME)
        .unwrap()
        .code
        .unwrap();
    join.join(b.owner(), true, &code, "Pixel phone").unwrap();
    wait(|| host.status().state == PairingPhase::Approval);
    assert_eq!(host.decide(true).unwrap().state, PairingPhase::Paired);
    remember(&book_a, host.take_paired());
    assert!(host.take_paired().is_none(), "handed out only once");
    wait(|| join.status().state == JoinPhase::Paired);
    remember(&book_b, join.take_paired());
    (book_a, book_b)
}
fn run(f: impl std::future::Future<Output = TestResult>) -> TestResult {
    tauri::async_runtime::block_on(f)
}

#[test]
fn pairing_remembers_the_name_and_address_and_the_list_shows_both_devices() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    let (book_a, book_b) = pair(&a, &b);
    // The laptop was told the phone's own name and saw its address; the phone knows the laptop's address.
    let phone = book_a.get(&print(&b)).unwrap();
    assert_eq!(phone.name.as_deref(), Some("Pixel phone"));
    assert_eq!(phone.address, Some(loopback()));
    assert_eq!(book_b.get(&print(&a)).unwrap().address, Some(loopback()));
    let list = devices(&a.owner(), &book_a, ListenState::On);
    assert_eq!(list.devices.len(), 2);
    assert!(list.devices[0].this_device && list.devices[0].fingerprint == print(&a));
    assert!(!list.devices[1].this_device && list.devices[1].fingerprint == print(&b));
    assert_eq!(list.devices[1].name.as_deref(), Some("Pixel phone"));
    assert_eq!(list.devices[1].address.as_deref(), Some("127.0.0.1"));
    // Both devices show the same two fingerprints, so a person can compare them.
    let other = devices(&b.owner(), &book_b, ListenState::Off);
    assert_eq!(other.devices[0].fingerprint, print(&b));
    assert_eq!(other.devices[1].fingerprint, print(&a));
    assert!(other.devices[1].name.is_none());
    // A device in no group lists nothing.
    let alone = Fixture::new().unwrap();
    assert!(
        devices(&alone.owner(), &PeerBook::in_memory(), ListenState::Off)
            .devices
            .is_empty()
    );
}

#[test]
fn paired_devices_reach_each_other_both_ways_and_the_listener_learns_the_address() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    let (book_a, book_b) = pair(&a, &b);
    let (host_a, host_b) = (
        LinkHost::start(a.owner(), book_a.clone(), 0).unwrap(),
        LinkHost::start(b.owner(), book_b.clone(), 0).unwrap(),
    );
    // Forget where the phone was: it is learned again when it connects.
    let forgetful = Arc::new(PeerBook::in_memory());
    let blind = run(test(&a.owner(), &forgetful, &print(&b), host_b.port()));
    assert_eq!(blind, TestResult::Failed(TestFailure::NoAddress));
    // The phone tests the laptop: it works, and the laptop now knows where the phone is.
    assert!(matches!(
        run(test(&b.owner(), &book_b, &print(&a), host_a.port())),
        TestResult::Ok { .. }
    ));
    // The laptop tests the phone in return.
    assert!(matches!(
        run(test(&a.owner(), &book_a, &print(&b), host_b.port())),
        TestResult::Ok { .. }
    ));
    assert_eq!(book_a.get(&print(&b)).unwrap().address, Some(loopback()));
}

#[test]
fn an_unknown_address_a_dead_port_a_stranger_and_a_wrong_device_are_told_apart() {
    let (a, b, c) = (
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
    );
    let (book_a, book_b) = pair(&a, &b);
    let host_a = LinkHost::start(a.owner(), book_a.clone(), 0).unwrap();
    // Not a paired device of this group at all.
    let nobody = run(test(
        &b.owner(),
        &book_b,
        "0000 0000 0000 0000",
        host_a.port(),
    ));
    assert_eq!(nobody, TestResult::Failed(TestFailure::NotPaired));
    assert_eq!(
        run(test(&b.owner(), &book_b, &print(&c), host_a.port())),
        TestResult::Failed(TestFailure::NotPaired)
    );
    // Nothing listens there any more.
    let dead_port = {
        let gone = LinkHost::start(a.owner(), book_a.clone(), 0).unwrap();
        gone.port()
    };
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        run(test(&b.owner(), &book_b, &print(&a), dead_port)),
        TestResult::Failed(TestFailure::Unreachable)
    );
    // Something else answers where the laptop used to be: it is not that paired device.
    let host_c = LinkHost::start(c.owner(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    assert_eq!(
        run(test(&b.owner(), &book_b, &print(&a), host_c.port())),
        TestResult::Failed(TestFailure::NotTrusted)
    );
}

#[test]
fn a_device_that_is_not_in_the_group_is_refused_before_any_data() {
    let (a, b, stranger) = (
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
    );
    let (book_a, _) = pair(&a, &b);
    let host = LinkHost::start(a.owner(), book_a.clone(), 0).unwrap();
    let refused = tauri::async_runtime::block_on(async {
        let runtime = stranger.owner();
        let me = OwnedDeviceIdentity::reopen(runtime.store()).unwrap();
        let key = OwnedTlsKey::production(
            runtime.clone(),
            me.public_identity().unwrap(),
            CertificateRole::Client,
        )
        .unwrap();
        // It knows the laptop's real key (so the laptop is not the problem); the laptop does not know it.
        let connector =
            tokio_rustls::TlsConnector::from(client_config_for(key, &a.public, LINK_ALPN).unwrap());
        let socket = tokio::net::TcpStream::connect((loopback(), host.port()))
            .await
            .unwrap();
        let server = rustls::pki_types::ServerName::try_from("arthur.invalid").unwrap();
        let Ok(stream) = connector.connect(server, socket).await else {
            return true;
        };
        // TLS 1.3 lets the client finish first; the server's refusal shows on the first exchange.
        use super::pairing_ceremony::Wire;
        let mut wire = Frames {
            stream,
            wait: Duration::from_secs(5),
        };
        let _ = wire
            .send(b"ARTHUR-LINK-PING1................".to_vec())
            .await;
        wire.recv().await.is_err()
    });
    assert!(refused);
    assert!(
        book_a.get(&print(&stranger)).is_none(),
        "a stranger is never remembered"
    );
}

#[test]
fn the_listener_follows_the_switch_and_reports_a_busy_port() {
    let a = Fixture::new().unwrap();
    let book = Arc::new(PeerBook::in_memory());
    let service = LinkService::default();
    assert_eq!(service.state(), ListenState::Off);
    service.reconcile(&a.owner(), &book, true, 0);
    assert_eq!(service.state(), ListenState::On);
    assert!(service.port().is_some());
    service.reconcile(&a.owner(), &book, true, 0);
    assert_eq!(service.state(), ListenState::On);
    service.reconcile(&a.owner(), &book, false, 0);
    assert_eq!(service.state(), ListenState::Off);
    // A busy port is reported, and listening starts once it is free.
    let squatter = std::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let busy = squatter.local_addr().unwrap().port();
    service.reconcile(&a.owner(), &book, true, busy);
    assert_eq!(service.state(), ListenState::Unavailable);
    drop(squatter);
    service.reconcile(&a.owner(), &book, true, busy);
    assert_eq!(service.state(), ListenState::On);
    service.reconcile(&a.owner(), &book, false, busy);
    assert_eq!(service.state(), ListenState::Off);
}

#[test]
fn a_typed_address_is_kept_only_for_a_paired_device_and_only_if_it_is_private() {
    let (a, b, c) = (
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
    );
    pair(&a, &b);
    let book = PeerBook::in_memory();
    let saved = set_address(&a.owner(), &book, &print(&b), " 192.168.1.20 ");
    assert!(saved.saved && saved.reason.is_none());
    assert_eq!(
        book.get(&print(&b)).unwrap().address,
        Some(IpAddr::from([192, 168, 1, 20]))
    );
    for bad in [
        "8.8.8.8",
        "0.0.0.0",
        "224.0.0.1",
        "not an ip",
        "",
        "192.168.1.20:47631",
    ] {
        let answer = set_address(&a.owner(), &book, &print(&b), bad);
        assert!(!answer.saved, "{bad}");
        assert_eq!(answer.reason, Some(AddressProblem::InvalidAddress), "{bad}");
    }
    assert_eq!(
        book.get(&print(&b)).unwrap().address,
        Some(IpAddr::from([192, 168, 1, 20]))
    );
    // Not a device of this group, and not this device itself either.
    for other in [print(&c), print(&a)] {
        let answer = set_address(&a.owner(), &book, &other, "192.168.1.21");
        assert_eq!(answer.reason, Some(AddressProblem::NotPaired));
    }
    assert!(book.get(&print(&c)).is_none());
}

#[test]
fn pairing_registers_each_devices_journal_origin_to_it_on_both_devices() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    let origin_a = a
        .owner()
        .store()
        .journal_origin()
        .expect("a journal origin");
    let origin_b = b
        .owner()
        .store()
        .journal_origin()
        .expect("a journal origin");
    assert_ne!(origin_a, origin_b);
    pair(&a, &b);
    // Both devices hold the same signed history, so both can say who writes under which origin.
    for device in [&a, &b] {
        let owner = device.owner();
        let registry = NetworkRegistry::candidate(owner.store()).unwrap();
        assert_eq!(registry.origins_of(&a.public).unwrap(), vec![origin_a]);
        assert_eq!(registry.origins_of(&b.public).unwrap(), vec![origin_b]);
    }
    // Registering the admin's origin again changes nothing (no new signed update).
    let owner = a.owner();
    let registry = NetworkRegistry::candidate(owner.store()).unwrap();
    let epoch = registry.root().unwrap().epoch;
    let admin = OwnedDeviceIdentity::reopen(owner.store()).unwrap();
    registry.register_admin_origin(&admin, origin_a).unwrap();
    assert_eq!(registry.root().unwrap().epoch, epoch);
}

#[test]
fn a_paired_device_stays_trusted_until_it_is_revoked_not_for_an_hour() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    pair(&a, &b);
    for device in [&a, &b] {
        let owner = device.owner();
        // Every member of the group, the new one included, has no expiry.
        assert_eq!(
            owner
                .store()
                .query_i64_for_test("SELECT min(expires) FROM e_members"),
            i64::MAX
        );
        // So it is still trusted a day, a month or a year of app running time later.
        let registry = NetworkRegistry::candidate(owner.store()).unwrap();
        let other = if device.public == a.public {
            &b.public
        } else {
            &a.public
        };
        let local = device.public.peer_id();
        for later in [3_601u64, 86_400, 31_536_000] {
            registry.binding(local, other, later).unwrap();
        }
    }
}

#[test]
fn turning_sync_off_closes_the_listener_and_the_device_keeps_working_as_before() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    let (_, book_b) = pair(&a, &b);
    let ob = b.owner();
    let service = LinkService::default();
    // Sync on and a paired device: this device listens for it.
    service.reconcile(&ob, &book_b, true, 0);
    let port = service.port().expect("listening");
    let address = std::net::SocketAddr::new(loopback(), port);
    assert!(std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_ok());
    // The switch goes off: nothing listens any more.
    service.reconcile(&ob, &book_b, false, 0);
    assert_eq!(service.state(), ListenState::Off);
    let mut closed = false;
    for _ in 0..100 {
        if std::net::TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err() {
            closed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(closed, "the listener must close when sync is turned off");
    // Capture and reading keep working exactly as without sync (the journal keeps recording).
    let saved = ob
        .store()
        .create(crate::storage::capture_store::CreateCaptureInput {
            source: "text".into(),
            content: "written with sync off".into(),
            project_id: None,
        })
        .unwrap();
    assert!(ob.store().list().unwrap().iter().any(|c| c.id == saved.id));
}
