//! Trusted-baseline snapshot: the signed-original profile bootstraps history from a
//! TLS-authenticated unsigned snapshot, seals the high-water mark locally, and then
//! extends it with ordinary signed events. Real Windows CNG/TLS/owners; synthetic data.
use super::*;

fn prepare(lab: &Lab) {
    for peer in [&lab.a, &lab.b] {
        let owner = peer.owner();
        f::install_history(owner.store());
        f::install_d4(owner.store());
    }
}
async fn bootstrap_between(lab: &Lab, source: &Fixture, target: &Fixture, id: Uuid, lose: bool) {
    let ao = source.owner();
    let bo = target.owner();
    let a = SignedImportStore::synthetic(ao.store());
    let b = SignedImportStore::synthetic(bo.store());
    let session = Uuid::new_v4();
    let at = lab.trust(source, target, session);
    let bt = lab.trust(target, source, session);
    let (wire, mut ta, tb) = connect(lab, source, target, session).await;
    ta.lose_receipts = lose;
    let cancel = Cancellation::default();
    let mut ea = SyncEngine::start(&a, ta, &at, &Clock, &cancel).unwrap();
    let mut eb = SyncEngine::start(&b, tb, &bt, &Clock, &cancel).unwrap();
    ea.bootstrap(id).unwrap();
    for _ in 0..512 {
        wire.transfer().await.unwrap();
        let aa = ea.tick().unwrap();
        let bb = eb.tick().unwrap();
        if !aa && !bb {
            assert_eq!(eb.status, SyncStatus::CleanlyApplied);
            assert!(!ea.needs_attention && !eb.needs_attention);
            wire.abort(Error::Disconnected);
            wire.assert_closed();
            return;
        }
    }
    panic!("bounded baseline bootstrap did not quiesce");
}
fn baseline(peer: &Fixture) -> Vec<(i64, Vec<u8>)> {
    let owner = peer.owner();
    let c = owner.store().connection.lock().unwrap();
    let mut q = c
        .prepare("SELECT seq,hash FROM e2_baselines ORDER BY origin")
        .unwrap();
    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
fn seals(peer: &Fixture) -> Vec<(i64, Vec<u8>)> {
    let owner = peer.owner();
    let c = owner.store().connection.lock().unwrap();
    let mut q = c
        .prepare("SELECT seq,hash FROM e2_origin_seals ORDER BY origin")
        .unwrap();
    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn baseline_01_snapshot_over_the_signed_profile_seals_the_high_water_mark() {
    native_io_lab::execute(async {
        let lab = Lab::new();
        prepare(&lab);
        bootstrap_between(&lab, &lab.a, &lab.b, Uuid::new_v4(), false).await;
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
        // Snapshot history carries no author signatures; the receiver sealed it itself.
        assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_originals"), 0);
        let base = baseline(&lab.b);
        assert_eq!(base.len(), 1);
        assert_eq!(base, seals(&lab.b));
        assert!(count(&lab.b, "SELECT count(*) FROM import_events") >= 1);
    });
}

#[test]
fn baseline_02_post_h_signed_events_extend_the_baseline_and_survive_reopen() {
    native_io_lab::execute(async {
        let mut lab = Lab::configured(false, Some(|s| f::captures(s, &[])));
        prepare(&lab);
        let owner = lab.a.owner();
        let series = f::CaptureSeries::new(owner.store());
        series.append("before H");
        bootstrap_between(&lab, &lab.a, &lab.b, Uuid::new_v4(), false).await;
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
        let base = baseline(&lab.b);
        assert_eq!(base, seals(&lab.b));
        series.append("after H, ordinary signed catch-up");
        exchange(&lab, &lab.a, &lab.b, false).await;
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 2);
        // Only the post-H original carries a signature; the baseline is unchanged.
        assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_originals"), 1);
        assert_eq!(baseline(&lab.b), base);
        let sealed = seals(&lab.b);
        assert_eq!(sealed.len(), 1);
        assert_eq!(sealed[0].0, base[0].0 + 1);
        // The prefix is re-verified from disk after both owners reopen.
        drop(series);
        drop(owner);
        lab.a.reopen_candidate().unwrap();
        lab.b.reopen_candidate().unwrap();
        exchange(&lab, &lab.a, &lab.b, false).await;
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 2);
        assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_originals"), 1);
    });
}

#[test]
fn baseline_03_a_tampered_local_seal_refuses_later_signed_events() {
    native_io_lab::execute(async {
        let lab = Lab::configured(false, Some(|s| f::captures(s, &[])));
        prepare(&lab);
        let owner = lab.a.owner();
        let series = f::CaptureSeries::new(owner.store());
        series.append("before H");
        bootstrap_between(&lab, &lab.a, &lab.b, Uuid::new_v4(), false).await;
        {
            let b = lab.b.owner();
            b.store()
                .connection
                .lock()
                .unwrap()
                .execute("UPDATE e2_origin_seals SET hash=randomblob(32)", [])
                .unwrap();
        }
        series.append("after H");
        let ao = lab.a.owner();
        let bo = lab.b.owner();
        let a = SignedImportStore::synthetic(ao.store());
        let b = SignedImportStore::synthetic(bo.store());
        let session = Uuid::new_v4();
        let at = lab.trust(&lab.a, &lab.b, session);
        let bt = lab.trust(&lab.b, &lab.a, session);
        let (wire, ta, tb) = connect(&lab, &lab.a, &lab.b, session).await;
        let cancel = Cancellation::default();
        let mut ea = SyncEngine::start(&a, ta, &at, &Clock, &cancel).unwrap();
        let mut eb = SyncEngine::start(&b, tb, &bt, &Clock, &cancel).unwrap();
        let mut refused = false;
        for _ in 0..64 {
            let _ = wire.transfer().await;
            let _ = ea.tick();
            if eb.tick().is_err() {
                refused = true;
                break;
            }
        }
        assert!(refused || eb.status != SyncStatus::CleanlyApplied);
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
        assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_originals"), 0);
    });
}

#[test]
fn baseline_04_lost_ack_reopen_and_exact_retry_keep_one_baseline() {
    native_io_lab::execute(async {
        let mut lab = Lab::new();
        prepare(&lab);
        let id = Uuid::new_v4();
        bootstrap_between(&lab, &lab.a, &lab.b, id, true).await;
        let applied = "SELECT count(*) FROM bootstrap_units WHERE outcome='applied'";
        assert_eq!(count(&lab.a, applied), 0);
        assert_eq!(count(&lab.b, applied), 1);
        let before = baseline(&lab.b);
        assert_eq!(before.len(), 1);
        lab.a.reopen_candidate().unwrap();
        lab.b.reopen_candidate().unwrap();
        bootstrap_between(&lab, &lab.a, &lab.b, id, false).await;
        assert_eq!(baseline(&lab.b), before);
        assert_eq!(seals(&lab.b), before);
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
        assert_eq!(count(&lab.a, applied), 1);
    });
}

#[test]
fn baseline_05_commit_failure_sends_no_ack_seals_nothing_and_retries_cleanly() {
    native_io_lab::execute(async {
        let mut lab = Lab::new();
        prepare(&lab);
        let id = Uuid::new_v4();
        {
            let session = Uuid::new_v4();
            let ao = lab.a.owner();
            let bo = lab.b.owner();
            let a = SignedImportStore::synthetic(ao.store());
            let b = SignedImportStore::synthetic(bo.store());
            let at = lab.trust(&lab.a, &lab.b, session);
            let bt = lab.trust(&lab.b, &lab.a, session);
            let (wire, ta, tb) = connect(&lab, &lab.a, &lab.b, session).await;
            let cancel = Cancellation::default();
            let mut ea = SyncEngine::start(&a, ta, &at, &Clock, &cancel).unwrap();
            let mut eb = SyncEngine::start(&b, tb, &bt, &Clock, &cancel).unwrap();
            bo.store().connection.lock().unwrap().execute_batch("CREATE TABLE baseline_commit_fault(peer TEXT REFERENCES import_members(peer) DEFERRABLE INITIALLY DEFERRED); CREATE TEMP TRIGGER baseline_commit_failure AFTER UPDATE OF outcome ON bootstrap_units WHEN NEW.outcome='applied' BEGIN INSERT INTO baseline_commit_fault VALUES('absent'); END;").unwrap();
            ea.bootstrap(id).unwrap();
            let mut failed = None;
            for _ in 0..512 {
                let _ = wire.transfer().await;
                let _ = ea.tick();
                match eb.tick() {
                    Err(e) => {
                        failed = Some(e);
                        break;
                    }
                    Ok(false) => {}
                    Ok(true) => {}
                }
            }
            assert_eq!(failed, Some(Error::CommitUncertain));
            assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 0);
            assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_baselines"), 0);
            assert_eq!(count(&lab.b, "SELECT count(*) FROM e2_origin_seals"), 0);
            assert_eq!(
                count(
                    &lab.b,
                    "SELECT count(*) FROM bootstrap_units WHERE outcome='applied'"
                ),
                0
            );
            wire.abort(Error::Disconnected);
        }
        lab.a.reopen_candidate().unwrap();
        lab.b.reopen_candidate().unwrap();
        bootstrap_between(&lab, &lab.a, &lab.b, id, false).await;
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
        assert_eq!(baseline(&lab.b), seals(&lab.b));
        assert_eq!(baseline(&lab.b).len(), 1);
    });
}

#[test]
fn baseline_06_a_snapshot_with_a_different_incarnation_is_refused() {
    native_io_lab::execute(async {
        let mut lab = Lab::configured(false, Some(|s| f::captures(s, &[])));
        prepare(&lab);
        {
            let owner = lab.a.owner();
            let series = f::CaptureSeries::new(owner.store());
            series.append("incarnation one");
            bootstrap_between(&lab, &lab.a, &lab.b, Uuid::new_v4(), false).await;
        }
        let before = (baseline(&lab.b), seals(&lab.b));
        assert_eq!(before.0.len(), 1);
        // Reactivating the journal seals incarnation one and mints incarnation two.
        lab.a.reopen_candidate().unwrap();
        lab.b.reopen_candidate().unwrap();
        {
            let owner = lab.a.owner();
            let series = f::CaptureSeries::new(owner.store());
            series.append("incarnation two");
        }
        let session = Uuid::new_v4();
        let ao = lab.a.owner();
        let bo = lab.b.owner();
        let a = SignedImportStore::synthetic(ao.store());
        let b = SignedImportStore::synthetic(bo.store());
        let at = lab.trust(&lab.a, &lab.b, session);
        let bt = lab.trust(&lab.b, &lab.a, session);
        let (wire, ta, tb) = connect(&lab, &lab.a, &lab.b, session).await;
        let cancel = Cancellation::default();
        let mut ea = SyncEngine::start(&a, ta, &at, &Clock, &cancel).unwrap();
        let mut eb = SyncEngine::start(&b, tb, &bt, &Clock, &cancel).unwrap();
        ea.bootstrap(Uuid::new_v4()).unwrap();
        let mut refused = false;
        for _ in 0..512 {
            let _ = wire.transfer().await;
            let _ = ea.tick();
            if eb.tick().is_err() {
                refused = true;
                break;
            }
        }
        // Either the engine refused it or it was held as unsupported; in no case is
        // the sealed prefix replaced or extended by the second incarnation.
        assert!(refused || eb.status != SyncStatus::CleanlyApplied);
        assert_eq!((baseline(&lab.b), seals(&lab.b)), before);
        assert_eq!(count(&lab.b, "SELECT count(*) FROM captures"), 1);
    });
}
