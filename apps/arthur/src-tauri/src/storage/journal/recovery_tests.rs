//! Sync must never block capture: when the journal cannot be used, the store drops the
//! observers, records why, and every write goes on as a plain transaction.
use super::storage_tests::upgrade;
use super::sync_fixtures as f;
use super::Limits;
use crate::storage::capture_store::{CaptureStore, CreateCaptureInput};

fn observers(s: &CaptureStore) -> i64 {
    s.query_i64_for_test(
        "SELECT count(*) FROM sqlite_master WHERE type='trigger' AND name LIKE 'sync_observe_%'",
    )
}
fn captures(s: &CaptureStore) -> i64 {
    s.query_i64_for_test("SELECT count(*) FROM captures")
}
fn save(s: &CaptureStore, text: &str) {
    s.create(CreateCaptureInput {
        source: "text".into(),
        content: text.into(),
        project_id: None,
    })
    .unwrap();
}

#[test]
fn a_database_the_journal_cannot_start_on_still_opens_and_keeps_working() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("arthur.db");
    {
        // A v9 database holding a row the journal codec cannot represent (its id is not a UUID).
        let v9 = CaptureStore::open_v9(&path).unwrap();
        v9.execute_sql_for_test(&format!(
            "INSERT INTO captures(id,source,content,created_at,project_id) VALUES('not-a-uuid','text','legacy','2026-01-01T00:00:00Z','{}')",
            crate::storage::migrations::INBOX_PROJECT_ID
        ));
    }
    let s = CaptureStore::open(&path).unwrap();
    assert!(s.in_recovery() && !s.journal_active());
    assert_eq!(observers(&s), 0);
    assert_eq!(
        s.query_i64_for_test("SELECT count(*) FROM sync_recovery"),
        1
    );
    // Capture keeps working, and the old row is untouched.
    let before = captures(&s);
    save(&s, "still saving");
    assert_eq!(captures(&s), before + 1);
    drop(s);
    // The recovery record survives a restart: the journal stays off, writes still work.
    let again = CaptureStore::open(&path).unwrap();
    assert!(again.in_recovery());
    save(&again, "after restart");
    assert_eq!(captures(&again), before + 2);
}

#[test]
fn a_journal_refusal_on_a_write_falls_back_and_the_same_write_still_succeeds() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    // A payload budget no event fits in: the journal refuses the first write.
    let tiny = Limits {
        payload: 1,
        ..Limits::candidate()
    };
    s.activate_journal(tiny, None).unwrap();
    assert!(s.journal_active());
    let before = captures(&s);
    save(&s, "this write must not be lost");
    assert_eq!(captures(&s), before + 1);
    assert!(s.in_recovery() && !s.journal_active());
    assert_eq!(observers(&s), 0);
    // Later writes are plain and fine.
    save(&s, "and the next one");
    assert_eq!(captures(&s), before + 2);
}

#[test]
fn a_domain_error_is_not_a_journal_failure_and_does_not_start_recovery() {
    let s = CaptureStore::open_in_memory().unwrap();
    assert!(s.journal_active());
    s.create_project("Alpha").unwrap();
    assert!(s.create_project("Alpha").is_err());
    assert!(!s.in_recovery() && s.journal_active());
    assert!(observers(&s) > 0);
}

#[test]
fn claim_transitions_fall_back_to_the_plain_path_when_the_journal_refuses() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    f::seed_legacy(&s);
    f::seed_graph(&s);
    upgrade(&s);
    let tiny = Limits {
        payload: 1,
        ..Limits::candidate()
    };
    s.activate_journal(tiny, None).unwrap();
    let claim = s.query_text_for_test("SELECT id FROM pending_claims");
    s.defer_pending_claim(&claim, None).unwrap();
    assert!(s.in_recovery());
    assert_eq!(
        s.query_text_for_test("SELECT state FROM pending_claims"),
        "deferred"
    );
    s.reopen_pending_claim(&claim).unwrap();
    assert_eq!(
        s.query_text_for_test("SELECT state FROM pending_claims"),
        "open"
    );
}

mod status {
    use super::*;
    use crate::storage::journal::status::{JournalState, RecoveryReason};

    #[test]
    fn an_ordinary_database_reports_an_active_journal_and_no_pairing() {
        let status = CaptureStore::open_in_memory().unwrap().sync_status();
        assert_eq!(status.journal, JournalState::Active);
        assert_eq!((status.recovery_reason, status.recovered_at), (None, None));
        assert_eq!((status.paired_devices, status.last_sync_at), (0, None));
    }

    #[test]
    fn a_store_without_the_journal_schema_reports_off() {
        let status = CaptureStore::open_v9_in_memory().unwrap().sync_status();
        assert_eq!(status.journal, JournalState::Off);
    }

    #[test]
    fn a_failed_start_reports_recovery_with_a_coarse_reason_and_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("arthur.db");
        {
            let v9 = CaptureStore::open_v9(&path).unwrap();
            v9.execute_sql_for_test(&format!(
                "INSERT INTO captures(id,source,content,created_at,project_id) VALUES('not-a-uuid','text','legacy','2026-01-01T00:00:00Z','{}')",
                crate::storage::migrations::INBOX_PROJECT_ID
            ));
        }
        let status = CaptureStore::open(&path).unwrap().sync_status();
        assert_eq!(status.journal, JournalState::Recovery);
        assert_eq!(status.recovery_reason, Some(RecoveryReason::StartFailed));
        assert!(status.recovered_at.is_some_and(|t| t.contains('T')));
        // The same answer after a restart, from the recorded reason.
        let again = CaptureStore::open(&path).unwrap().sync_status();
        assert_eq!(again.recovery_reason, Some(RecoveryReason::StartFailed));
    }

    #[test]
    fn a_refused_write_reports_recovery_with_the_write_reason() {
        let s = CaptureStore::open_v9_in_memory().unwrap();
        upgrade(&s);
        let tiny = Limits {
            payload: 1,
            ..Limits::candidate()
        };
        s.activate_journal(tiny, None).unwrap();
        save(&s, "triggers the refusal");
        let status = s.sync_status();
        assert_eq!(status.journal, JournalState::Recovery);
        assert_eq!(status.recovery_reason, Some(RecoveryReason::WriteRefused));
    }
}
