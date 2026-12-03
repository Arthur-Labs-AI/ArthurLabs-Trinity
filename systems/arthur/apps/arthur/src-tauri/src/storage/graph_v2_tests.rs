use super::capture_store::{CaptureStore, CreateCaptureInput};
use super::graph_v2_claims::ProjectionError;
use super::lineage_store::Changes;
use super::migrations::{self, INBOX_PROJECT_ID};
use super::project_store::ProjectError;
use super::relation_store::NewRelation;
use crate::graph_v2::claims::{
    ClaimExtractor, Extraction, ExtractionFailure, ExtractionStatus, Snapshot,
};
use crate::graph_v2::project::{Availability, EmbeddingIdentity, Initialization};
use crate::providers::graph_embedding::OPTIONS;
use crate::recall::testing::{run, Lab};
use crate::sync_api::ValidatedEvent;
use std::sync::atomic::{AtomicUsize, Ordering};

fn identity(index: usize) -> EmbeddingIdentity {
    OPTIONS[index].identity("2026-11-16T00:00:00Z".into())
}

#[test]
fn project_config_and_journal_rollback_together_and_survive_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("p1.db");
    let project_id = {
        let store = CaptureStore::open(&path).unwrap();
        assert!(store.journal_active());
        store.execute_sql_for_test(
            "CREATE TEMP TRIGGER fail_cg2 BEFORE INSERT ON cg2_embedding_state
            BEGIN SELECT RAISE(ABORT,'injected configuration failure'); END;",
        );
        let count = store.query_i64_for_test("SELECT count(*) FROM sync_bundles");
        assert!(store
            .create_graph_project("Atomic", &identity(0), false)
            .is_err());
        assert_eq!(store.list_projects(false).unwrap().len(), 1);
        assert_eq!(
            store.query_i64_for_test("SELECT count(*) FROM cg2_embedding_state"),
            0
        );
        assert_eq!(
            store.query_i64_for_test("SELECT count(*) FROM sync_bundles"),
            count
        );
        assert!(store.journal_active());
        store.execute_sql_for_test("DROP TRIGGER fail_cg2");
        let project = store
            .create_graph_project("Atomic", &identity(0), false)
            .unwrap();
        assert_eq!(
            store.query_i64_for_test("SELECT count(*) FROM sync_bundles"),
            count + 1
        );
        project.id
    };
    let reopened = CaptureStore::open(&path).unwrap();
    let config = reopened.graph_embedding(&project_id).unwrap().unwrap();
    assert_eq!(config.identity, identity(0));
    assert_eq!(config.initialization, Initialization::PendingIndex);
    let connection = reopened.connection.lock().unwrap();
    assert!(connection
        .execute(
            "UPDATE projects SET graph_embedding=NULL WHERE id=?1",
            [&project_id]
        )
        .is_err());
}

#[test]
fn synced_create_carries_identity_only_through_the_existing_project_observer() {
    let source = CaptureStore::open_in_memory().unwrap();
    let project = source
        .create_graph_project("Sync test", &identity(2), true)
        .unwrap();
    source.rename_project(&project.id, "Renamed").unwrap();
    let events = super::sync_store::test_events(&source);
    assert_eq!(events.len(), 2);
    let mut events: Vec<_> = events
        .into_iter()
        .map(|event| ValidatedEvent::parse(event).unwrap())
        .collect();
    events.sort_by_key(|event| event.envelope().identity.seq);
    let event = &events[0];
    let encoded = std::str::from_utf8(&event.envelope().bytes).unwrap();
    assert!(encoded.contains("graph_embedding"));
    assert!(!encoded.contains("cloudConsent"));
    assert!(!encoded.contains("availability"));
    let target = CaptureStore::open_in_memory().unwrap();
    {
        let mut connection = target.connection.lock().unwrap();
        let tx = connection.transaction().unwrap();
        let peer = uuid::Uuid::new_v4().to_string();
        tx.execute("INSERT INTO import_members VALUES(?1,1,1)", [&peer])
            .unwrap();
        for event in &events {
            let envelope = event.envelope();
            let id = &envelope.identity;
            // Stage the already-validated envelope in the import ledger. The
            // materializer requires the durable import row for its FK proofs.
            tx.execute("INSERT INTO import_events(event,bundle,origin,incarnation,seq,hash,bytes,outcome,chain_ok,peer)
                VALUES(?1,?2,?3,?4,?5,?6,?7,'applied',1,?8)",
                rusqlite::params![id.event.to_string(),id.bundle.to_string(),id.origin.to_string(),
                    id.incarnation.to_string(),id.seq,id.hash.as_slice(),envelope.bytes,peer]).unwrap();
            assert!(super::journal::g3::materialize(&tx, event).unwrap());
            super::journal::g3::observers_restored(&tx).unwrap();
        }
        tx.commit().unwrap();
    }
    let config = target.graph_embedding(&project.id).unwrap().unwrap();
    assert_eq!(config.identity, identity(2));
    assert!(!config.cloud_consent);
    assert_eq!(config.availability, Availability::Unchecked);
    assert_eq!(config.initialization, Initialization::Paused);
    assert_eq!(target.get_project(&project.id).unwrap().name, "Renamed");
    assert!(super::sync_store::test_events(&target)
        .iter()
        .all(|event| event.identity.origin == events[0].envelope().identity.origin));
    assert_eq!(
        target
            .graph_embedding(&project.id)
            .unwrap()
            .unwrap()
            .identity,
        identity(2)
    );
    assert!(target.journal_active());
}

#[test]
fn inbox_is_paused_until_explicit_selection_and_revocation_does_not_unlock_it() {
    let store = CaptureStore::open_in_memory().unwrap();
    assert!(store.graph_embedding(INBOX_PROJECT_ID).unwrap().is_none());
    let capture = store
        .create(CreateCaptureInput {
            source: "text".into(),
            content: "Inbox still captures.".into(),
            project_id: None,
        })
        .unwrap();
    assert_eq!(capture.project_id, INBOX_PROJECT_ID);
    assert_eq!(
        store.initialize_inbox_graph(&identity(2), false),
        Err(ProjectError::EmbeddingSelectionRequired)
    );
    let config = store.initialize_inbox_graph(&identity(2), true).unwrap();
    assert_eq!(
        store.initialize_inbox_graph(&identity(0), false),
        Err(ProjectError::EmbeddingLocked)
    );
    let revoked = store
        .set_graph_embedding_state(INBOX_PROJECT_ID, &config, false, Availability::Unchecked)
        .unwrap();
    assert_eq!(revoked.initialization, Initialization::Paused);
    assert!(!revoked.cloud_consent);
    assert_eq!(revoked.identity, config.identity);
    assert!(store
        .set_graph_embedding_state(INBOX_PROJECT_ID, &config, true, Availability::Available)
        .is_err());
    let reauthorized = store
        .set_graph_embedding_state(INBOX_PROJECT_ID, &revoked, true, Availability::Available)
        .unwrap();
    assert_eq!(reauthorized.initialization, Initialization::PendingIndex);
}

#[test]
fn v13_migration_rolls_back_layout_and_keeps_recorded_recovery_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.db");
    let mut conn = rusqlite::Connection::open(&path).unwrap();
    migrations::migrate_with(&mut conn, &migrations::STEPS[..12]).unwrap();
    assert!(migrations::migrate_with_fault_for_test(
        &mut conn,
        &migrations::STEPS,
        13,
        migrations::MigrationFaultPoint::AfterVersionBump
    )
    .is_err());
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 12);
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM pragma_table_info('projects') WHERE name='graph_embedding'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    conn.execute_batch("CREATE TABLE sync_recovery(id INTEGER PRIMARY KEY, reason TEXT NOT NULL, at TEXT NOT NULL);
        INSERT INTO sync_recovery VALUES(1,'fixture','2026-11-16T00:00:00Z');
        DROP TRIGGER sync_observe_projects_insert; DROP TRIGGER sync_observe_projects_update; DROP TRIGGER sync_observe_projects_delete;").unwrap();
    drop(conn);
    let recovered = CaptureStore::open(&path).unwrap();
    assert!(recovered.in_recovery());
    assert!(recovered
        .create_graph_project("Recovery", &identity(1), false)
        .is_ok());
    assert!(recovered
        .graph_embedding(INBOX_PROJECT_ID)
        .unwrap()
        .is_none());
}

#[test]
fn manual_edge_conflict_leaves_objects_revisions_and_relations_intact() {
    let lab = Lab::new();
    let source = lab
        .store
        .create_graph_project("Source", &identity(0), false)
        .unwrap();
    let dest = lab
        .store
        .create_graph_project("Destination", &identity(1), false)
        .unwrap();
    let a = lab.object(&source.id, "idea", "First", "An idea");
    let b = lab.object(&source.id, "idea", "Second", "Another idea");
    let edge = lab
        .store
        .create_relation(
            NewRelation {
                kind: "extends".into(),
                source_object_id: a.clone(),
                target_object_id: b.clone(),
            },
            "user",
        )
        .unwrap();
    let revision = lab.store.current_revision_id_of(&a).unwrap();
    let failure = lab.store.move_knowledge_object(&a, &dest.id).unwrap_err();
    let error = serde_json::to_value(failure).unwrap();
    assert_eq!(error["code"], "manual_edge_move_conflict");
    assert_eq!(error["relations"][0]["relationId"], edge.id);
    assert_eq!(error["relations"][0]["otherObjectId"], b);
    assert_eq!(lab.store.project_of_object(&a).unwrap(), Some(source.id));
    assert_eq!(lab.store.current_revision_id_of(&a).unwrap(), revision);
    assert_eq!(lab.store.list_relations().unwrap(), vec![edge]);
}

fn seed_objects() -> serde_json::Value {
    let seed: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../docs/architecture/cognitive-graph-v2/seed-development.json"
    ))
    .unwrap();
    seed["projects"][1]["checkpoints"][0]["objects"].clone()
}

struct Scripted {
    extraction: Extraction,
    fail: bool,
    calls: AtomicUsize,
}
impl ClaimExtractor for Scripted {
    fn version(&self) -> &str {
        "scripted/p1-fixture.1"
    }

    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = std::result::Result<Extraction, ExtractionFailure>>
                + Send
                + 'a,
        >,
    > {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let mut extraction = self.extraction.clone();
        extraction.key = snapshot.key.clone();
        Box::pin(async move {
            if self.fail {
                return Err(ExtractionFailure::Unavailable);
            }
            Ok(extraction)
        })
    }
}

fn fixture(index: usize) -> (Snapshot, Scripted) {
    let objects = seed_objects();
    let extraction = serde_json::from_value(objects[index]["extraction"].clone()).unwrap();
    let snapshot = serde_json::from_value(objects[index]["snapshot"].clone()).unwrap();
    (
        snapshot,
        Scripted {
            extraction,
            fail: false,
            calls: AtomicUsize::new(0),
        },
    )
}

#[test]
fn fixtures_preserve_one_five_and_zero_claims_and_required_qualifiers() {
    let lab = Lab::new();
    let project = lab
        .store
        .create_graph_project("Claims", &identity(0), false)
        .unwrap();
    for (index, expected) in [(0, 5), (1, 1), (2, 0)] {
        let (source, scripted) = fixture(index);
        let body = if source.body.is_empty() {
            &source.title
        } else {
            &source.body
        };
        let obj = lab.object(&project.id, "idea", &source.title, body);
        let projected = run(lab.store.project_graph_claims(&project.id, &obj, &scripted)).unwrap();
        assert_eq!(projected.extraction.claims.len(), expected);
        if index == 0 {
            let claims = &projected.extraction.claims;
            assert_eq!(claims[2].quantifiers[0].quote, "Не всички");
            assert_eq!(
                claims[2].polarity,
                crate::graph_v2::claims::Polarity::Negative
            );
            assert_eq!(claims[3].conditions.len(), 2);
            assert_eq!(
                claims[3].modality,
                crate::graph_v2::claims::Modality::Requirement
            );
        }
        let cached = run(lab.store.project_graph_claims(&project.id, &obj, &scripted)).unwrap();
        assert_eq!(cached.fingerprint, projected.fingerprint);
        assert_eq!(scripted.calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            cached.extraction.claims.first().map(|c| &c.id),
            projected.extraction.claims.first().map(|c| &c.id)
        );
        assert!(lab
            .store
            .current_graph_claims(INBOX_PROJECT_ID, &obj)
            .is_err());
    }
    let rows = lab
        .store
        .list_current_graph_claims(&project.id, "", 2)
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        lab.store
            .list_current_graph_claims(&project.id, &rows[1].extraction.key.object.0, 2)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn projection_rejects_corrupt_anchors_stale_revisions_and_away_back_moves() {
    let lab = Lab::new();
    let project = lab
        .store
        .create_graph_project("One", &identity(0), false)
        .unwrap();
    let target = lab
        .store
        .create_graph_project("Two", &identity(1), false)
        .unwrap();
    let (source, scripted) = fixture(1);
    let object = lab.object(&project.id, "idea", &source.title, &source.body);
    let input = lab.store.graph_claim_source(&project.id, &object).unwrap();
    let mut corrupt = fixture(1).1;
    corrupt.extraction.claims[0].anchors[0].quote = "unanchored".into();
    assert!(matches!(
        run(lab
            .store
            .project_graph_claims(&project.id, &object, &corrupt)),
        Err(ProjectionError::Provider(
            ExtractionFailure::MalformedOutput
        ))
    ));
    assert_eq!(
        lab.store
            .current_graph_claims(&project.id, &object)
            .unwrap()
            .unwrap()
            .extraction
            .status,
        ExtractionStatus::Failed
    );
    let projection = run(lab
        .store
        .project_graph_claims(&project.id, &object, &scripted))
    .unwrap();
    let body = "A new current revision.";
    lab.store
        .update_object(
            &object,
            Changes {
                body: Some(body.into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(lab
        .store
        .current_graph_claims(&project.id, &object)
        .unwrap()
        .is_none());
    assert!(matches!(
        lab.store
            .save_graph_claims(&input, scripted.version(), projection.extraction),
        Err(ProjectionError::StaleSource)
    ));
    let input = lab.store.graph_claim_source(&project.id, &object).unwrap();
    let empty = run(fixture(2).1.extract(input.snapshot())).unwrap();
    lab.store
        .move_knowledge_object(&object, &target.id)
        .unwrap();
    assert!(lab.store.graph_claim_source(&project.id, &object).is_err());
    assert!(lab
        .store
        .current_graph_claims(&target.id, &object)
        .unwrap()
        .is_none());
    lab.store
        .move_knowledge_object(&object, &project.id)
        .unwrap();
    assert!(matches!(
        lab.store
            .save_graph_claims(&input, scripted.version(), empty),
        Err(ProjectionError::StaleSource)
    ));
}

#[test]
fn partial_and_complete_projections_are_durable_and_do_not_rewrite_source() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("claims.db");
    let (source, scripted) = fixture(0);
    let (project_id, object, revision) = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let project = lab
            .store
            .create_graph_project("Durable claims", &identity(1), false)
            .unwrap();
        let object = lab.object(&project.id, "idea", &source.title, &source.body);
        let mut partial = fixture(0).1;
        partial.extraction.status = ExtractionStatus::Partial;
        partial.extraction.claims.truncate(1);
        let saved = run(lab
            .store
            .project_graph_claims(&project.id, &object, &partial))
        .unwrap();
        assert_eq!(saved.extraction.status, ExtractionStatus::Partial);
        (project.id, object, saved.extraction.key.revision)
    };
    let store = CaptureStore::open(&path).unwrap();
    let old = store
        .current_graph_claims(&project_id, &object)
        .unwrap()
        .unwrap();
    assert_eq!(old.extraction.status, ExtractionStatus::Partial);
    let mut unavailable = fixture(0).1;
    unavailable.fail = true;
    assert!(matches!(
        run(store.project_graph_claims(&project_id, &object, &unavailable)),
        Err(ProjectionError::Provider(ExtractionFailure::Unavailable))
    ));
    assert_eq!(
        store
            .current_graph_claims(&project_id, &object)
            .unwrap()
            .unwrap()
            .extraction
            .status,
        ExtractionStatus::Partial
    );
    let completed = run(store.project_graph_claims(&project_id, &object, &scripted)).unwrap();
    assert_eq!(completed.extraction.key.revision, revision);
    assert_eq!(completed.extraction.claims.len(), 5);
    let idea = store.get_knowledge_object(&object).unwrap().unwrap();
    assert_eq!((idea.title, idea.body), (source.title, source.body));
    drop(store);
    let reopened = CaptureStore::open(&path).unwrap();
    let current = reopened
        .current_graph_claims(&project_id, &object)
        .unwrap()
        .unwrap();
    assert_eq!(current.fingerprint, completed.fingerprint);
    assert_eq!(
        current.extraction.claims[0].id,
        completed.extraction.claims[0].id
    );
}

#[test]
fn legacy_project_events_keep_the_legacy_row_shape() {
    let store = CaptureStore::open_in_memory().unwrap();
    let legacy = store.create_project("Legacy project").unwrap();
    assert!(store.graph_embedding(&legacy.id).unwrap().is_none());
    let events = super::sync_store::test_events(&store);
    assert_eq!(events.len(), 1);
    let decoded = ValidatedEvent::parse(events.into_iter().next().unwrap()).unwrap();
    let op = match &decoded.core().operations[0] {
        crate::sync_api::codec::Operation::RecordCreate(op) => op,
        _ => panic!("expected a project create"),
    };
    assert_eq!(op.after.len(), 5);
    assert!(!op.after.contains_key("graph_embedding"));
}

#[test]
fn extractor_upgrade_changes_fingerprints_and_rejects_a_late_older_result() {
    let lab = Lab::new();
    let project = lab
        .store
        .create_graph_project("Extractor versions", &identity(0), false)
        .unwrap();
    let (source, scripted) = fixture(1);
    let object = lab.object(&project.id, "idea", &source.title, &source.body);
    let first = run(lab
        .store
        .project_graph_claims(&project.id, &object, &scripted))
    .unwrap();
    let input = lab.store.graph_claim_source(&project.id, &object).unwrap();
    let newer = lab
        .store
        .save_graph_claims(&input, "scripted/p1-fixture.2", first.extraction.clone())
        .unwrap();
    assert_ne!(first.fingerprint, newer.fingerprint);
    assert_ne!(first.extraction.claims[0].id, newer.extraction.claims[0].id);
    assert!(matches!(
        lab.store
            .save_graph_claims(&input, scripted.version(), first.extraction),
        Err(ProjectionError::StaleProjection)
    ));
    assert_eq!(
        lab.store
            .current_graph_claims(&project.id, &object)
            .unwrap()
            .unwrap()
            .fingerprint,
        newer.fingerprint
    );
}
