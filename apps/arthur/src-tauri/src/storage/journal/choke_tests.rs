//! The choke point behaves like a plain transaction when the journal is off and like one
//! journal event per call when it is on, with identical domain results and rollback.
use super::storage_tests::upgrade;
use super::{JournalFailure, JournaledError, Limits};
use crate::storage::capture_store::CaptureStore;
use crate::storage::project_store::{self as projects, ProjectError};

fn count(s: &CaptureStore, table: &str) -> i64 {
    s.query_i64_for_test(&format!("SELECT count(*) FROM {table}"))
}

fn create(s: &CaptureStore, name: &str) -> Result<projects::Project, JournaledError<ProjectError>> {
    s.journaled_write(|w| w.domain(|c| projects::create_project_in(c, name)))
}

fn journaled() -> CaptureStore {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    s.activate_journal(Limits::candidate(), None).unwrap();
    s
}

#[test]
fn without_a_journal_it_is_a_plain_transaction() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    assert!(!s.journal_active());
    let base = count(&s, "projects");
    let p = create(&s, "plain").unwrap();
    assert_eq!(count(&s, "projects"), base + 1);
    // A domain error rolls everything back.
    let r: Result<(), JournaledError<ProjectError>> = s.journaled_write(|w| {
        w.domain(|c| projects::create_project_in(c, "second"))?;
        w.domain(|c| projects::create_project_in(c, "plain"))
            .map(|_| ())
    });
    assert!(matches!(r, Err(JournaledError::Domain(_))));
    assert_eq!(count(&s, "projects"), base + 1);
    assert_eq!(p.name, "plain");
}

#[test]
fn with_a_journal_each_call_is_exactly_one_event_with_the_same_result() {
    let s = journaled();
    assert!(s.journal_active());
    let (base, events) = (count(&s, "projects"), count(&s, "sync_bundles"));
    let p = create(&s, "journaled").unwrap();
    assert_eq!(p.name, "journaled");
    assert_eq!(count(&s, "projects"), base + 1);
    assert_eq!(count(&s, "sync_bundles"), events + 1);
    // Two domain steps in one call are still one event.
    s.journaled_write(|w| -> Result<(), ProjectError> {
        w.domain(|c| projects::create_project_in(c, "a"))?;
        w.domain(|c| projects::create_project_in(c, "b"))?;
        Ok(())
    })
    .unwrap();
    assert_eq!(count(&s, "projects"), base + 3);
    assert_eq!(count(&s, "sync_bundles"), events + 2);
}

#[test]
fn a_domain_error_rolls_back_the_rows_and_leaves_no_event() {
    let s = journaled();
    create(&s, "kept").unwrap();
    let (base, bundles) = (count(&s, "projects"), count(&s, "sync_bundles"));
    let r: Result<(), JournaledError<ProjectError>> = s.journaled_write(|w| {
        w.domain(|c| projects::create_project_in(c, "lost"))?;
        w.domain(|c| projects::create_project_in(c, "kept"))
            .map(|_| ())
    });
    assert!(matches!(r, Err(JournaledError::Domain(_))));
    assert_eq!(count(&s, "projects"), base);
    assert_eq!(count(&s, "sync_bundles"), bundles);
    // The journal stays usable after a domain error.
    create(&s, "after").unwrap();
    assert_eq!(count(&s, "projects"), base + 1);
}

#[test]
fn a_v10_store_refuses_unrouted_writes_which_is_why_every_writer_must_use_the_choke_point() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    let direct = s.connection.lock().unwrap().execute(
        "INSERT INTO projects(id,name,created_at,updated_at) VALUES('p','x','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
        [],
    );
    assert!(direct.is_err());
}

#[test]
fn activation_is_idempotent_and_failure_is_named() {
    let s = journaled();
    s.activate_journal(Limits::candidate(), None).unwrap();
    // A store without the v10 schema cannot activate a journal.
    let plain = CaptureStore::open_v9_in_memory().unwrap();
    assert_eq!(
        plain.activate_journal(Limits::candidate(), None),
        Err(JournalFailure::Rejected)
    );
    assert!(!plain.journal_active());
}
