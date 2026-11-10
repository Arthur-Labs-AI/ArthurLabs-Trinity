//! Two real devices (real device keys), paired through the pairing services, then the sync engine over
//! the real TLS 1.3 link between them: the production trust, framing and listener, on the import
//! tables the tests install. Loopback is never LAN attestation.
#![cfg(any(windows, target_os = "android"))]
use super::{g3, storage::JournalKernel};
use crate::storage::{
    capture_store::{CaptureStore, CreateCaptureInput},
    enrollment_store::NetworkRegistry,
    peer_link::{sync_with, LinkHost},
    security_peer_link_tests::pair,
    security_tls_tests::Fixture,
    sync_store::{self, CandidateSyncStore},
};
use crate::sync_api::{SyncStatus, SyncStore};
use crate::sync_peers::PeerBook;
use std::{
    collections::BTreeSet,
    net::{IpAddr, SocketAddr},
    sync::Arc,
};
use uuid::Uuid;

fn synthetic(store: &CaptureStore) -> crate::sync_api::Result<Box<dyn SyncStore + '_>> {
    Ok(Box::new(CandidateSyncStore::synthetic(store)))
}

/// The import ledger of each device, set up from the group they really formed: the group's network
/// and epoch, the peer as a member, and the peer's registered journal origins.
fn install_import(a: &Fixture, b: &Fixture) {
    for (x, y) in [(a, b), (b, a)] {
        let owner = x.owner();
        let registry = NetworkRegistry::candidate(owner.store()).unwrap();
        let root = registry.root().unwrap();
        sync_store::install_candidate(
            owner.store(),
            root.network,
            x.public.peer_id(),
            &[(y.public.peer_id(), root.epoch)],
        )
        .unwrap();
        g3::install(owner.store()).unwrap();
        // Both devices' origins: a session moves the changes of each.
        let origins: BTreeSet<Uuid> = registry
            .origins_of(&y.public)
            .unwrap()
            .into_iter()
            .chain(registry.origins_of(&x.public).unwrap())
            .collect();
        assert_eq!(
            origins.len(),
            2,
            "the registry names one origin for each device"
        );
        // Permission is recorded for the group's real epoch (the test helper assumes epoch 1).
        let c = owner.store().connection.lock().unwrap();
        for origin in &origins {
            c.execute(
                "INSERT INTO import_origin_permissions(peer,origin,epoch,enabled) VALUES(?1,?2,?3,1)",
                rusqlite::params![y.public.peer_id().to_string(), origin.to_string(), root.epoch],
            )
            .unwrap();
        }
    }
}

fn captures(device: &Fixture) -> Vec<String> {
    let owner = device.owner();
    let c = owner.store().connection.lock().unwrap();
    let mut q = c
        .prepare("SELECT id||'|'||source||'|'||content||'|'||ifnull(project_id,'') FROM captures ORDER BY id")
        .unwrap();
    q.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}
fn imported(device: &Fixture, outcome: &str) -> i64 {
    device.owner().store().query_i64_for_test(&format!(
        "SELECT count(*) FROM import_events WHERE outcome='{outcome}'"
    ))
}

#[test]
fn two_paired_devices_exchange_captures_through_the_real_engine_over_real_tls() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    pair(&a, &b);
    install_import(&a, &b);
    let (oa, ob) = (a.owner(), b.owner());
    let (ka, kb) = (
        JournalKernel::activate(oa.store()).unwrap(),
        JournalKernel::activate(ob.store()).unwrap(),
    );
    let project = ka.write(|w| w.create_project("Shared project")).unwrap();
    ka.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: "From the laptop: 原文 and emoji 🚀".into(),
            project_id: Some(project.id.clone()),
        })
    })
    .unwrap();
    // B listens (as a paired device does while sync is on); A dials it.
    let host_b =
        LinkHost::start_with(ob.clone(), Arc::new(PeerBook::in_memory()), 0, synthetic).unwrap();
    let to_b = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    let store_a = CandidateSyncStore::synthetic(oa.store());

    assert!(captures(&b).is_empty());
    let report = sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    assert_eq!(report.status, SyncStatus::CleanlyApplied);
    assert!(!report.needs_attention);
    assert_eq!(captures(&a), captures(&b));
    assert_eq!(captures(&b).len(), 1);
    assert_eq!(
        imported(&b, "applied"),
        2,
        "the project and the capture arrived"
    );
    assert_eq!(
        imported(&b, "rejected") + imported(&b, "conflict") + imported(&b, "deferred"),
        0
    );

    // The same session again adds nothing: no duplicates.
    sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    assert_eq!(captures(&a), captures(&b));
    assert_eq!(imported(&b, "applied"), 2);

    // And the other way: a capture made on B reaches A, over the same connection direction.
    kb.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: "From the phone".into(),
            project_id: Some(project.id.clone()),
        })
    })
    .unwrap();
    let report = sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    assert_eq!(report.status, SyncStatus::CleanlyApplied);
    assert_eq!(captures(&a), captures(&b));
    assert_eq!(captures(&a).len(), 2);
    assert_eq!(imported(&a, "applied"), 1);
}

#[test]
fn a_device_outside_the_group_gets_no_sync() {
    let (a, b, stranger) = (
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
    );
    pair(&a, &b);
    install_import(&a, &b);
    let ob = b.owner();
    let host_b =
        LinkHost::start_with(ob.clone(), Arc::new(PeerBook::in_memory()), 0, synthetic).unwrap();
    let address = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    // The stranger knows B's real key (so it can dial) but is not a member of B's group.
    let os = stranger.owner();
    let store = CandidateSyncStore::synthetic(os.store());
    assert!(sync_with(&os, &store, &b.public, address).is_err());
    assert_eq!(imported(&b, "applied"), 0);
}
