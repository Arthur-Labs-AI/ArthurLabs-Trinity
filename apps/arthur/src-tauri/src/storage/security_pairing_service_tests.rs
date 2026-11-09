//! The pairing service the screens use, driven the way the screens drive it: start, poll, approve.
#![cfg(any(windows, target_os = "android"))]
use super::{pairing_endpoint::join, security_tls_tests::Fixture};
use crate::commands::pairing::{PairingError, PairingPhase, PairingService};
use crate::commands::sync;
use crate::native_security::pairing_qr::Invitation;
use crate::storage::pairing_ceremony::JoinerOutcome;
use crate::sync_settings::SyncSettings;
use std::{net::IpAddr, time::Duration};

const LIFETIME: Duration = Duration::from_secs(300);
fn loopback() -> Vec<IpAddr> {
    vec![IpAddr::from([127, 0, 0, 1])]
}
fn wait_for(service: &PairingService, wanted: PairingPhase) {
    for _ in 0..200 {
        if service.status().state == wanted {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("never reached {wanted:?}, stuck at {:?}", service.status());
}
fn dial(device: &Fixture, code: &str) -> std::thread::JoinHandle<JoinerOutcome> {
    let runtime = device.owner();
    let invitation = Invitation::decode(code).unwrap();
    std::thread::spawn(move || {
        tauri::async_runtime::block_on(join(&runtime, &invitation, "Pixel phone")).unwrap()
    })
}

#[test]
fn it_needs_sync_on_and_an_address() {
    let a = Fixture::new().unwrap();
    let service = PairingService::default();
    let off = service.start(a.owner(), false, &loopback(), LIFETIME);
    assert_eq!(off.unwrap_err().code, "sync_off");
    let nowhere = service.start(a.owner(), true, &[], LIFETIME);
    assert_eq!(nowhere.unwrap_err().code, "no_address");
    assert_eq!(service.status().state, PairingPhase::Idle);
    assert_eq!(
        service.decide(true).unwrap_err(),
        service.decide(false).unwrap_err()
    );
    assert_eq!(service.decide(true).unwrap_err().code, "nothing_to_approve");
}

#[test]
fn a_device_is_added_through_the_screens_calls() {
    let a = Fixture::new().unwrap();
    let b = Fixture::new().unwrap();
    let service = PairingService::default();
    let started = service
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap();
    assert_eq!(started.state, PairingPhase::Waiting);
    let code = started.code.clone().unwrap();
    assert!(code.starts_with("ARTHUR1:"));
    assert!(started.seconds_left.unwrap() <= 300 && started.seconds_left.unwrap() > 290);
    // A second code cannot be started while this one is live.
    let twice: Result<_, PairingError> = service.start(a.owner(), true, &loopback(), LIFETIME);
    assert_eq!(twice.unwrap_err().code, "already_running");
    let joined = dial(&b, &code);
    wait_for(&service, PairingPhase::Approval);
    let asking = service.status();
    let pending = asking.pending.unwrap();
    assert_eq!(pending.name, "Pixel phone");
    assert!(!pending.fingerprint.is_empty());
    assert!(asking.code.is_some());
    let done = service.decide(true).unwrap();
    assert_eq!(done.state, PairingPhase::Paired);
    assert!(done.code.is_none() && done.pending.is_none());
    assert_eq!(joined.join().unwrap(), JoinerOutcome::Paired);
    // The overall status now counts the device, and cancelling a finished result clears it.
    let settings = SyncSettings::in_memory(true);
    let status = sync::status(a.owner().store(), &settings);
    assert_eq!(status.paired_devices, 1);
    assert_eq!(service.cancel().state, PairingPhase::Idle);
}

#[test]
fn refusing_cancelling_and_starting_again() {
    let a = Fixture::new().unwrap();
    let b = Fixture::new().unwrap();
    let service = PairingService::default();
    let code = service
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap()
        .code
        .unwrap();
    let joined = dial(&b, &code);
    wait_for(&service, PairingPhase::Approval);
    assert_eq!(service.decide(false).unwrap().state, PairingPhase::Rejected);
    assert_eq!(joined.join().unwrap(), JoinerOutcome::Rejected);
    assert_eq!(
        sync::status(a.owner().store(), &SyncSettings::in_memory(true)).paired_devices,
        0
    );
    // A refused code is finished; a new one starts, and cancelling it ends it.
    let fresh = service
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap();
    assert_ne!(fresh.code.unwrap(), code);
    let cancelled = service.cancel();
    assert_eq!(cancelled.state, PairingPhase::Cancelled);
    assert!(cancelled.code.is_none());
    assert_eq!(service.cancel().state, PairingPhase::Idle);
}

#[test]
fn the_countdown_ends_the_invitation() {
    let a = Fixture::new().unwrap();
    let service = PairingService::default();
    service
        .start(a.owner(), true, &loopback(), Duration::from_millis(500))
        .unwrap();
    wait_for(&service, PairingPhase::Expired);
    assert!(service.status().code.is_none());
}
