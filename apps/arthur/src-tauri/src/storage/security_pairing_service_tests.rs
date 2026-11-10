//! The pairing service the screens use, driven the way the screens drive it: start, poll, approve.
#![cfg(any(windows, target_os = "android"))]
use super::{pairing_endpoint::join, security_tls_tests::Fixture};
use crate::commands::pairing::{
    JoinPhase, JoinService, JoinView, PairingError, PairingPhase, PairingService,
};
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

fn join_wait(service: &JoinService, wanted: JoinPhase) -> JoinView {
    for _ in 0..400 {
        let view = service.status();
        if view.state == wanted {
            return view;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("never reached {wanted:?}, stuck at {:?}", service.status());
}

#[test]
fn a_device_joins_through_the_join_service_and_the_group_counts_it() {
    let a = Fixture::new().unwrap();
    let b = Fixture::new().unwrap();
    let host = PairingService::default();
    let join = JoinService::default();
    let code = host
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap()
        .code
        .unwrap();
    // A copy of the code can carry spaces and line breaks.
    let pasted = format!("  {}\n{} ", &code[..40], &code[40..]);
    let started = join
        .join(b.owner(), true, &pasted, "  Pixel phone ")
        .unwrap();
    assert_eq!(started.state, JoinPhase::Connecting);
    // A second try while this one runs is refused.
    assert_eq!(
        join.join(b.owner(), true, &code, "Pixel phone")
            .unwrap_err()
            .code,
        "already_running"
    );
    wait_for(&host, PairingPhase::Approval);
    assert_eq!(host.status().pending.unwrap().name, "Pixel phone");
    assert_eq!(host.decide(true).unwrap().state, PairingPhase::Paired);
    let done = join_wait(&join, JoinPhase::Paired);
    assert!(done.reason.is_none());
    let settings = SyncSettings::in_memory(true);
    assert_eq!(sync::status(b.owner().store(), &settings).paired_devices, 1);
    // A finished result is cleared by cancel; a device in a group cannot join another.
    assert_eq!(join.cancel().state, JoinPhase::Idle);
    let again = join.join(b.owner(), true, &code, "Pixel phone");
    assert_eq!(again.unwrap_err().code, "already_paired");
}

#[test]
fn the_join_service_refuses_bad_input_before_it_connects() {
    let b = Fixture::new().unwrap();
    let join = JoinService::default();
    let good = "ARTHUR1:00";
    let code = |r: Result<JoinView, PairingError>| r.unwrap_err().code;
    assert_eq!(code(join.join(b.owner(), false, good, "Phone")), "sync_off");
    assert_eq!(code(join.join(b.owner(), true, good, "   ")), "name_needed");
    assert_eq!(
        code(join.join(b.owner(), true, good, &"x".repeat(49))),
        "name_needed"
    );
    assert_eq!(
        code(join.join(b.owner(), true, good, "Ph\none")),
        "name_needed"
    );
    assert_eq!(
        code(join.join(b.owner(), true, "", "Phone")),
        "invalid_code"
    );
    assert_eq!(
        code(join.join(b.owner(), true, good, "Phone")),
        "invalid_code"
    );
    assert_eq!(join.status().state, JoinPhase::Idle);
}

#[test]
fn a_refused_join_says_so_and_a_join_can_be_cancelled() {
    let a = Fixture::new().unwrap();
    let b = Fixture::new().unwrap();
    let host = PairingService::default();
    let join = JoinService::default();
    let code = host
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap()
        .code
        .unwrap();
    join.join(b.owner(), true, &code, "Pixel phone").unwrap();
    wait_for(&host, PairingPhase::Approval);
    host.decide(false).unwrap();
    assert_eq!(join_wait(&join, JoinPhase::Rejected).reason, None);
    assert_eq!(join.cancel().state, JoinPhase::Idle);
    // Nobody is listening any more: the code is dead, so the attempt fails as unreachable.
    let late = join.join(b.owner(), true, &code, "Pixel phone");
    assert!(late.is_ok());
    let failed = join_wait(&join, JoinPhase::Failed);
    assert!(failed.reason.is_some());
    assert_eq!(join.cancel().state, JoinPhase::Idle);
    // Cancelling a join that waits for approval stops it.
    let fresh = host
        .start(a.owner(), true, &loopback(), LIFETIME)
        .unwrap()
        .code
        .unwrap();
    join.join(b.owner(), true, &fresh, "Pixel phone").unwrap();
    wait_for(&host, PairingPhase::Approval);
    assert_eq!(join.cancel().state, JoinPhase::Cancelled);
    assert_eq!(join.cancel().state, JoinPhase::Idle);
}

/// A real device has no identity until a person first adds or joins a device; both must create it.
#[test]
fn a_device_with_no_identity_yet_creates_it_when_adding_or_joining() {
    use crate::runtime::NativeRuntime;
    use crate::storage::device_identity_store::OwnedDeviceIdentity;
    use crate::sync_api::security::identity::DeviceIdentityStore;
    let fresh = || {
        let root = std::env::temp_dir().join(format!("arthur-fresh-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        NativeRuntime::acquire(&root).unwrap()
    };
    let has_identity =
        |r: &crate::runtime::RuntimeHandle| OwnedDeviceIdentity::reopen(r.store()).is_ok();
    let host_runtime = fresh();
    assert!(!has_identity(&host_runtime));
    let host = PairingService::default();
    let code = host
        .start(host_runtime.clone(), true, &loopback(), LIFETIME)
        .unwrap()
        .code
        .unwrap();
    assert!(has_identity(&host_runtime));
    let phone = fresh();
    assert!(!has_identity(&phone));
    let join = JoinService::default();
    join.join(phone.clone(), true, &code, "Pixel phone")
        .unwrap();
    wait_for(&host, PairingPhase::Approval);
    assert_eq!(host.decide(true).unwrap().state, PairingPhase::Paired);
    join_wait(&join, JoinPhase::Paired);
    assert!(has_identity(&phone));
    // The test keys are the test's own: remove them from the OS store.
    for runtime in [&host_runtime, &phone] {
        let _ = OwnedDeviceIdentity::reopen(runtime.store()).and_then(|i| i.invalidate_identity());
    }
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
