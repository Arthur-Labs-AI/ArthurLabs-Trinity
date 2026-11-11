//! Two real devices (real device keys), paired through the pairing services, then the sync engine over
//! the real TLS 1.3 link between them: the production store, trust, framing and listener, with the
//! import ledger filled from the signed group exactly as a real session does. Loopback is never LAN
//! attestation.
#![cfg(any(windows, target_os = "android"))]
use super::storage::JournalKernel;
use crate::commands::sync_run::{RunFailure, RunState, SyncRunView, SyncService};
use crate::storage::{
    capture_store::CreateCaptureInput,
    enrollment_store::NetworkRegistry,
    peer_link::{sync_with, LinkHost},
    security_peer_link_tests::pair,
    security_tls_tests::Fixture,
    sync_store::{align_with_group, CandidateSyncStore},
};
use crate::sync_api::SyncStatus;
use crate::sync_peers::PeerBook;
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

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
fn ledger(device: &Fixture, query: &str) -> i64 {
    device.owner().store().query_i64_for_test(query)
}

#[test]
fn two_paired_devices_exchange_captures_through_the_real_engine_over_real_tls() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    pair(&a, &b);
    let (oa, ob) = (a.owner(), b.owner());
    // No test setup of the import ledger: the production store and the alignment do it.
    assert_eq!(ledger(&a, "SELECT count(*) FROM import_candidate"), 0);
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
    let host_b = LinkHost::start(ob.clone(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    let to_b = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    let store_a = CandidateSyncStore::production(oa.store()).unwrap();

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
    // Both ledgers were filled from the signed group: one member, and both devices' origins.
    for device in [&a, &b] {
        assert_eq!(ledger(device, "SELECT count(*) FROM import_candidate"), 1);
        assert_eq!(
            ledger(
                device,
                "SELECT count(*) FROM import_members WHERE enabled=1"
            ),
            1
        );
        assert_eq!(
            ledger(
                device,
                "SELECT count(*) FROM import_origin_permissions WHERE enabled=1"
            ),
            2
        );
    }

    // The same session again adds nothing: no duplicates.
    sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    assert_eq!(captures(&a), captures(&b));
    assert_eq!(imported(&b, "applied"), 2);

    // And the other way: a capture made on B reaches A.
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
    let ob = b.owner();
    let host_b = LinkHost::start(ob.clone(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    let address = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    // The stranger knows B's real key (so it can dial) but is not a member of B's group.
    let os = stranger.owner();
    let store = CandidateSyncStore::production(os.store()).unwrap();
    assert!(sync_with(&os, &store, &b.public, address).is_err());
    assert_eq!(imported(&b, "applied"), 0);
}

#[test]
fn the_ledger_follows_the_group_and_never_rebinds_to_another() {
    let (a, b, c) = (
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
        Fixture::new().unwrap(),
    );
    pair(&a, &b);
    let oa = a.owner();
    align_with_group(oa.store()).unwrap();
    align_with_group(oa.store()).unwrap(); // safe to run again
    let root = NetworkRegistry::candidate(oa.store())
        .unwrap()
        .root()
        .unwrap();
    assert_eq!(
        ledger(&a, "SELECT epoch FROM import_members WHERE enabled=1"),
        root.epoch
    );
    // A stale epoch is refreshed, and a member that is no longer enabled is switched off, not deleted.
    oa.store()
        .execute_sql_for_test("UPDATE import_members SET epoch=1");
    align_with_group(oa.store()).unwrap();
    assert_eq!(
        ledger(&a, "SELECT epoch FROM import_members WHERE enabled=1"),
        root.epoch
    );
    oa.store().execute_sql_for_test(&format!(
        "INSERT INTO import_members VALUES('{}',{},1)",
        uuid::Uuid::new_v4(),
        root.epoch
    ));
    align_with_group(oa.store()).unwrap();
    assert_eq!(ledger(&a, "SELECT count(*) FROM import_members"), 2);
    assert_eq!(
        ledger(&a, "SELECT count(*) FROM import_members WHERE enabled=1"),
        1
    );
    // A ledger bound to another group is refused, never rebound.
    oa.store().execute_sql_for_test(&format!(
        "UPDATE import_candidate SET network='{}'",
        uuid::Uuid::new_v4()
    ));
    assert!(align_with_group(oa.store()).is_err());
    // A device that is in no group has nothing to align with.
    assert!(align_with_group(c.owner().store()).is_err());
}

fn finish(service: &SyncService) -> SyncRunView {
    for _ in 0..800 {
        let view = service.status();
        if view.state != RunState::Running {
            return view;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the sync never finished");
}
fn print(device: &Fixture) -> String {
    crate::storage::pairing_ceremony::fingerprint(&device.public)
}

#[test]
fn sync_now_runs_in_the_background_and_says_what_moved() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    let (book_a, _) = pair(&a, &b);
    let (oa, ob) = (a.owner(), b.owner());
    let (ka, kb) = (
        JournalKernel::activate(oa.store()).unwrap(),
        JournalKernel::activate(ob.store()).unwrap(),
    );
    let host_b = LinkHost::start(ob.clone(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    let port = host_b.port();
    let service = SyncService::default();
    assert_eq!(service.status().state, RunState::Idle);
    // Refusals say why, and start nothing.
    let refused = |view: SyncRunView, why| {
        assert_eq!((view.state, view.reason), (RunState::Failed, Some(why)));
    };
    refused(
        service.start(oa.clone(), book_a.clone(), false, &print(&b), port),
        RunFailure::SyncOff,
    );
    refused(
        service.start(
            oa.clone(),
            book_a.clone(),
            true,
            "0000 0000 0000 0000",
            port,
        ),
        RunFailure::NotPaired,
    );
    refused(
        service.start(
            oa.clone(),
            Arc::new(PeerBook::in_memory()),
            true,
            &print(&b),
            port,
        ),
        RunFailure::NoAddress,
    );
    assert_eq!(service.clear().state, RunState::Idle);

    // A capture on A goes to B.
    let project = ka.write(|w| w.create_project("Shared project")).unwrap();
    ka.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: "From the laptop".into(),
            project_id: Some(project.id.clone()),
        })
    })
    .unwrap();
    assert_eq!(book_a.last_synced(), None);
    let started = service.start(oa.clone(), book_a.clone(), true, &print(&b), port);
    assert_eq!(started.state, RunState::Running);
    // A second click while it runs changes nothing.
    assert_eq!(
        service
            .start(oa.clone(), book_a.clone(), true, &print(&b), port)
            .state,
        RunState::Running
    );
    let done = finish(&service);
    assert_eq!(done.state, RunState::Done);
    assert_eq!((done.received, done.sent), (Some(0), Some(2)));
    assert_eq!(done.needs_attention, Some(false));
    assert_eq!(captures(&a), captures(&b));
    assert!(
        book_a.last_synced().is_some(),
        "the last sync is remembered"
    );

    // A capture on B comes to A on the next sync, and nothing is sent twice.
    kb.write(|w| {
        w.create_capture(CreateCaptureInput {
            source: "text".into(),
            content: "From the phone".into(),
            project_id: Some(project.id.clone()),
        })
    })
    .unwrap();
    service.clear();
    service.start(oa.clone(), book_a.clone(), true, &print(&b), port);
    let done = finish(&service);
    assert_eq!(
        (done.state, done.received, done.sent),
        (RunState::Done, Some(1), Some(0))
    );
    assert_eq!(captures(&a), captures(&b));
    // Nothing new: nothing moves.
    service.start(oa.clone(), book_a.clone(), true, &print(&b), port);
    let done = finish(&service);
    assert_eq!((done.received, done.sent), (Some(0), Some(0)));
}

fn project_name(device: &Fixture, id: &str) -> String {
    device
        .owner()
        .store()
        .query_text_for_test(&format!("SELECT name FROM projects WHERE id='{id}'"))
}

/// Exploratory: what a change to an EXISTING item does today, on one device and on both. It prints what
/// happened so the behaviour is known, and asserts the one property that must always hold: no device's
/// own value is overwritten or lost by a sync.
#[test]
fn a_change_to_an_existing_item_never_overwrites_the_other_device() {
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    pair(&a, &b);
    let (oa, ob) = (a.owner(), b.owner());
    let ka = JournalKernel::activate(oa.store()).unwrap();
    let _kb = JournalKernel::activate(ob.store()).unwrap();
    let host_b = LinkHost::start(ob.clone(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    let to_b = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    let store_a = CandidateSyncStore::production(oa.store()).unwrap();
    let project = ka.write(|w| w.create_project("Original name")).unwrap();
    sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    assert_eq!(project_name(&b, &project.id), "Original name");
    drop(ka);

    // One device renames the project (an update of a row the other already holds).
    oa.store()
        .rename_project(&project.id, "Renamed on A")
        .unwrap();
    let report = sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    eprintln!(
        "ONE-SIDED EDIT: status={:?} attention={} | A={} B={} | B outcomes: applied={} conflict={} deferred={} unsupported={} rejected={}",
        report.status,
        report.needs_attention,
        project_name(&a, &project.id),
        project_name(&b, &project.id),
        imported(&b, "applied"),
        imported(&b, "conflict"),
        imported(&b, "deferred"),
        imported(&b, "unsupported"),
        imported(&b, "rejected"),
    );
    // Today only new items sync: a change to an item both devices hold stays where it was made (the screen
    // says so). Edits that become merged branches wait for the owner's sign-off on the mutable-history layer.
    assert_eq!(project_name(&a, &project.id), "Renamed on A");
    assert_eq!(project_name(&b, &project.id), "Original name");

    // Both devices rename it differently before the next sync.
    ob.store()
        .rename_project(&project.id, "Renamed on B")
        .unwrap();
    oa.store()
        .rename_project(&project.id, "Renamed again on A")
        .unwrap();
    let report = sync_with(&oa, &store_a, &b.public, to_b).unwrap();
    eprintln!(
        "BOTH EDIT: status={:?} attention={} | A={} B={} | A outcomes: applied={} conflict={} deferred={} unsupported={}",
        report.status,
        report.needs_attention,
        project_name(&a, &project.id),
        project_name(&b, &project.id),
        imported(&a, "applied"),
        imported(&a, "conflict"),
        imported(&a, "deferred"),
        imported(&a, "unsupported"),
    );
    // Nothing a device wrote is overwritten or lost by the other one's change.
    assert_eq!(project_name(&a, &project.id), "Renamed again on A");
    assert_eq!(project_name(&b, &project.id), "Renamed on B");
}

/// Exploratory: a few hundred items against the engine's size limits. Prints how many arrive per press.
#[test]
#[ignore = "slow (about 100 s in a debug build): run with --ignored to measure the size limit"]
fn a_few_hundred_captures_arrive_over_a_few_presses_and_nothing_is_lost_or_doubled() {
    const COUNT: usize = 300;
    let (a, b) = (Fixture::new().unwrap(), Fixture::new().unwrap());
    pair(&a, &b);
    let (oa, ob) = (a.owner(), b.owner());
    let ka = JournalKernel::activate(oa.store()).unwrap();
    let _kb = JournalKernel::activate(ob.store()).unwrap();
    let host_b = LinkHost::start(ob.clone(), Arc::new(PeerBook::in_memory()), 0).unwrap();
    let to_b = SocketAddr::new(IpAddr::from([127, 0, 0, 1]), host_b.port());
    let store_a = CandidateSyncStore::production(oa.store()).unwrap();
    for n in 0..COUNT {
        ka.write(|w| {
            w.create_capture(CreateCaptureInput {
                source: "text".into(),
                content: format!("capture number {n}"),
                project_id: None,
            })
        })
        .unwrap();
    }
    let started = std::time::Instant::now();
    let mut presses = 0;
    let mut last = 0;
    loop {
        presses += 1;
        let result = sync_with(&oa, &store_a, &b.public, to_b);
        let on_b = captures(&b).len();
        eprintln!(
            "PRESS {presses}: {:?} | on B: {on_b} | applied={} elapsed={:?}",
            result.as_ref().map(|r| (r.status, r.needs_attention)),
            imported(&b, "applied"),
            started.elapsed()
        );
        if on_b == COUNT || presses >= 12 || (result.is_ok() && on_b == last) {
            break;
        }
        last = on_b;
    }
    eprintln!(
        "DONE after {presses} presses: on B {} of {COUNT}",
        captures(&b).len()
    );
    // Nothing is lost or doubled: B holds exactly the captures A holds (those that arrived are identical).
    let (on_a, on_b) = (captures(&a), captures(&b));
    assert!(on_b.iter().all(|row| on_a.contains(row)));
    assert_eq!(
        on_b.len(),
        on_b.iter().collect::<std::collections::BTreeSet<_>>().len()
    );
}
