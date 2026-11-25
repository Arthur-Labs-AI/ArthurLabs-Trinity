//! P3: the project and capture writers go through the choke point. On a journaled store each
//! effectful call is exactly one event and a failed call leaves no event; on a plain store
//! the same calls give the same results as before.
use super::sync_fixtures as f;
use super::{storage_tests::upgrade, Limits};
use crate::storage::capture_store::{CaptureStore, CreateCaptureInput};
use crate::storage::migrations::INBOX_PROJECT_ID;

fn events(s: &CaptureStore) -> i64 {
    if s.journal_active() {
        s.query_i64_for_test("SELECT count(*) FROM sync_bundles")
    } else {
        0
    }
}
fn journaled() -> CaptureStore {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    upgrade(&s);
    s.activate_journal(Limits::candidate(), None).unwrap();
    s
}
fn capture(s: &CaptureStore, project: &str, text: &str) -> String {
    s.create(CreateCaptureInput {
        source: "text".into(),
        content: text.into(),
        project_id: Some(project.into()),
    })
    .unwrap()
    .id
}

/// The same sequence on any store; returns the observable end state without ids or times.
fn scenario(s: &CaptureStore, expect_events: bool) -> Vec<String> {
    let step = |s: &CaptureStore, before: i64, effectful: bool| {
        if expect_events {
            assert_eq!(events(s), before + i64::from(effectful));
        }
    };
    let mut seen = Vec::new();
    let e = events(s);
    let alpha = s.create_project("Alpha").unwrap();
    step(s, e, true);
    let e = events(s);
    s.rename_project(&alpha.id, "Alpha 2").unwrap();
    step(s, e, true);
    let e = events(s);
    let cap = capture(s, &alpha.id, "first note");
    step(s, e, true);
    let e = events(s);
    s.move_capture(&cap, INBOX_PROJECT_ID).unwrap();
    step(s, e, true);
    let e = events(s);
    s.archive_project(&alpha.id).unwrap();
    step(s, e, true);
    // Already archived: idempotent, nothing changed, so no event.
    let e = events(s);
    s.archive_project(&alpha.id).unwrap();
    step(s, e, false);
    let e = events(s);
    s.restore_project(&alpha.id).unwrap();
    step(s, e, true);
    // Failures change nothing and record nothing.
    let e = events(s);
    assert!(s.create_project("Alpha 2").is_err());
    assert!(s.rename_project(INBOX_PROJECT_ID, "x").is_err());
    assert!(s
        .create(CreateCaptureInput {
            source: "text".into(),
            content: "  ".into(),
            project_id: None
        })
        .is_err());
    assert!(s.move_capture("missing", INBOX_PROJECT_ID).is_err());
    step(s, e, false);
    for p in s.list_projects(true).unwrap() {
        seen.push(format!("{}|{}", p.name, p.archived_at.is_some()));
    }
    for c in s.list().unwrap() {
        seen.push(format!(
            "{}|{}|{}",
            c.content,
            c.source,
            c.project_id == INBOX_PROJECT_ID
        ));
    }
    seen.sort();
    seen
}

#[test]
fn a_journaled_store_records_one_event_per_effectful_call_and_none_on_failure() {
    scenario(&journaled(), true);
}

#[test]
fn journaled_and_plain_stores_end_in_the_same_state() {
    let plain = CaptureStore::open_v9_in_memory().unwrap();
    assert_eq!(scenario(&plain, false), scenario(&journaled(), true));
}

#[test]
fn moving_a_knowledge_object_is_one_event() {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    f::seed_legacy(&s);
    f::seed_graph(&s);
    upgrade(&s);
    s.activate_journal(Limits::candidate(), None).unwrap();
    let object = s.query_text_for_test("SELECT id FROM knowledge_objects LIMIT 1");
    let project = s.create_project("Target").unwrap();
    let e = events(&s);
    s.move_knowledge_object(&object, &project.id).unwrap();
    assert_eq!(events(&s), e + 1);
    assert_eq!(s.project_of_object(&object).unwrap(), Some(project.id));
}

fn seeded() -> CaptureStore {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    f::seed_legacy(&s);
    f::seed_graph(&s);
    upgrade(&s);
    s.activate_journal(Limits::candidate(), None).unwrap();
    s
}

#[test]
fn knowledge_graph_writers_are_one_event_each_and_idempotent_repeats_record_none() {
    use crate::storage::knowledge_store::NewKnowledgeObject;
    use crate::storage::lineage_store::Changes;
    use crate::storage::relation_store::NewRelation;
    let s = seeded();
    let object = s.query_text_for_test("SELECT id FROM knowledge_objects LIMIT 1");
    let root = s.query_text_for_test("SELECT current_revision_id FROM knowledge_objects LIMIT 1");

    // Lineage: an edit and a branch are one event each.
    let e = events(&s);
    let edit = s
        .update_object(
            &object,
            Changes {
                kind: None,
                title: Some("Edited".into()),
                body: None,
            },
        )
        .unwrap();
    assert_eq!(events(&s), e + 1);
    let e = events(&s);
    s.create_revision_from(
        &object,
        &root,
        Changes {
            kind: None,
            title: None,
            body: Some("branch body".into()),
        },
        false,
    )
    .unwrap();
    assert_eq!(events(&s), e + 1);
    let e = events(&s);
    s.restore_revision(&object, &root, &edit.id).unwrap();
    assert_eq!(events(&s), e + 1);

    // A distillation is one event, and repeating it writes nothing.
    let capture = capture(
        &s,
        crate::storage::migrations::INBOX_PROJECT_ID,
        "Delta Epsilon Zeta",
    );
    let object_input = || {
        vec![NewKnowledgeObject {
            kind: "idea".into(),
            title: "Delta".into(),
            body: "Delta body".into(),
            source_start: 0,
            source_end: 5,
        }]
    };
    let e = events(&s);
    let stored = s.record_distillation(&capture, object_input()).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(events(&s), e + 1);
    let e = events(&s);
    assert_eq!(
        s.record_distillation(&capture, object_input())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(events(&s), e);

    // Relations: one event, and the same edge again records nothing.
    let relation = || NewRelation {
        kind: "related_to".into(),
        source_object_id: stored[0].id.clone(),
        target_object_id: object.clone(),
    };
    let e = events(&s);
    s.create_relation(relation(), "user").unwrap();
    assert_eq!(events(&s), e + 1);
    let e = events(&s);
    s.create_relation(relation(), "user").unwrap();
    assert_eq!(events(&s), e);
}

/// Seeded v9 store (no journal) and seeded v10 store (journal on): same data.
fn seeded_plain() -> CaptureStore {
    let s = CaptureStore::open_v9_in_memory().unwrap();
    f::seed_legacy(&s);
    f::seed_graph(&s);
    s
}
fn review_state(s: &CaptureStore) -> String {
    format!(
        "{}|{}",
        s.query_text_for_test("SELECT state FROM pending_claims"),
        s.query_text_for_test("SELECT state FROM revision_proposals"),
    )
}

/// Each scenario changes claim and proposal state; the journal must record one event for
/// it and the end state must equal the plain path's.
fn review_scenario(name: &str, run: impl Fn(&CaptureStore)) {
    let plain = seeded_plain();
    run(&plain);
    let journaled = seeded();
    let e = events(&journaled);
    run(&journaled);
    assert_eq!(
        review_state(&plain),
        review_state(&journaled),
        "{name}: end state"
    );
    assert!(events(&journaled) > e, "{name}: recorded no event");
}

#[test]
fn proposal_review_is_journaled_with_the_same_outcome() {
    use crate::storage::proposal_store::{ReviewAction, ReviewRequest};
    review_scenario("approve", |s| {
        let proposal = s.query_text_for_test("SELECT id FROM revision_proposals");
        let base = s.query_text_for_test("SELECT base_revision_id FROM revision_proposals");
        s.review_revision_proposal(&ReviewRequest {
            proposal_id: proposal,
            action: ReviewAction::Approve,
            reviewed_revision_id: Some(base),
        })
        .unwrap();
    });
    review_scenario("reject", |s| {
        let proposal = s.query_text_for_test("SELECT id FROM revision_proposals");
        s.review_revision_proposal(&ReviewRequest {
            proposal_id: proposal,
            action: ReviewAction::Reject,
            reviewed_revision_id: None,
        })
        .unwrap();
    });
}

#[test]
fn claim_transitions_are_journaled_with_the_same_outcome() {
    use crate::storage::proposal_store::ClaimAction;
    review_scenario("defer then reopen", |s| {
        let claim = s.query_text_for_test("SELECT id FROM pending_claims");
        s.defer_pending_claim(&claim, None).unwrap();
        s.reopen_pending_claim(&claim).unwrap();
    });
    review_scenario("keep separate", |s| {
        let claim = s.query_text_for_test("SELECT id FROM pending_claims");
        s.separate_pending_claim(&claim, "user").unwrap();
    });
    review_scenario("resolve: defer", |s| {
        let claim = s.query_text_for_test("SELECT id FROM pending_claims");
        s.resolve_unresolved_claim(&claim, ClaimAction::Defer { due_at: None })
            .unwrap();
    });
}

#[test]
fn a_failed_review_keeps_its_original_error_and_records_nothing() {
    use crate::storage::proposal_store::{ReviewAction, ReviewError, ReviewRequest};
    let s = seeded();
    let e = events(&s);
    let r = s.review_revision_proposal(&ReviewRequest {
        proposal_id: "no-such-proposal".into(),
        action: ReviewAction::Reject,
        reviewed_revision_id: None,
    });
    assert_eq!(r.unwrap_err(), ReviewError::NotFound);
    assert_eq!(events(&s), e);
    let claim = s.query_text_for_test("SELECT id FROM pending_claims");
    let e = events(&s);
    let err = s.defer_pending_claim("missing", None).unwrap_err();
    assert!(matches!(
        err,
        crate::storage::identity_store::IdentityStoreError::NotFound(_)
    ));
    assert_eq!(events(&s), e);
    // The claim is untouched and still actionable.
    s.defer_pending_claim(&claim, None).unwrap();
}
