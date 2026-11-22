use super::*;
use crate::graph_v2::{
    claims::{
        Claim, ClaimExtractor, ClaimId, EpistemicStatus, ExtractionFailure, Field, Modality,
        Polarity, Snapshot, Span,
    },
    classification::{Completion, Input, ProviderFailure, Request},
    embedding,
    ontology::{Direction, Label, RelationKind},
    project::EmbeddingIdentity,
    CLAIMS_VERSION,
};
use crate::providers::graph_embedding::OPTIONS;
use crate::recall::testing::{run, Lab};
use crate::storage::{
    graph_v2_classification::tests::{answer, descriptor, policy},
    graph_v2_verification::tests::Judge,
    graph_v2_verification::Review,
    lineage_store::Changes,
};
use std::sync::atomic::AtomicUsize;

fn identity(index: usize) -> EmbeddingIdentity {
    OPTIONS[index].identity("2026-11-18T00:00:00Z".into())
}
fn create(lab: &Lab, index: usize) -> String {
    lab.store
        .create_graph_project(&format!("Evolution {index}"), &identity(index), false)
        .unwrap()
        .id
}
fn extraction(snapshot: &Snapshot, status: ExtractionStatus) -> Extraction {
    let mut offset = 0;
    let claims = snapshot
        .body
        .split_inclusive('\n')
        .enumerate()
        .filter_map(|(i, line)| {
            let start = offset;
            offset += line.len();
            let quote = line.trim_end_matches('\n');
            if quote.trim().is_empty() {
                return None;
            }
            Some(Claim {
                id: ClaimId(format!("claim-{i}")),
                statement: quote.into(),
                subject: if i == 0 {
                    "network".into()
                } else {
                    format!("extra-{i}")
                },
                predicate: "operation".into(),
                value: None,
                polarity: Polarity::Positive,
                modality: Modality::Requirement,
                epistemic_status: EpistemicStatus::Asserted,
                anchors: vec![Span {
                    field: Field::Body,
                    start_utf8: start,
                    end_utf8: start + quote.len(),
                    quote: quote.into(),
                }],
                context: vec![],
                context_group: None,
                conditions: vec![],
                quantifiers: vec![],
                scope: None,
                time: None,
            })
        })
        .collect();
    Extraction {
        version: CLAIMS_VERSION.into(),
        key: snapshot.key.clone(),
        status,
        claims,
    }
}
fn publish(lab: &Lab, project: &str, object: &str, status: ExtractionStatus) {
    let input = lab.store.graph_claim_source(project, object).unwrap();
    lab.store
        .save_graph_claims(
            &input,
            "evolution-fixture",
            extraction(input.snapshot(), status),
        )
        .unwrap();
}
struct Extractor;
impl ClaimExtractor for Extractor {
    fn version(&self) -> &str {
        "evolution-fixture"
    }
    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>> {
        Box::pin(async move { Ok(extraction(snapshot, ExtractionStatus::Complete)) })
    }
}
struct Embed(EmbeddingIdentity);
impl embedding::Provider for Embed {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.0
    }
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<embedding::Batch, embedding::Failure>>
    {
        Box::pin(async move {
            let mut vector = vec![0.0; self.0.dimensions as usize];
            vector[0] = 1.0;
            Ok(embedding::Batch {
                provider: self.0.provider.clone(),
                model: self.0.model.clone(),
                model_revision: self.0.revision.clone(),
                inputs: vec![Some(vector); texts.len()],
                input_tokens: Some(10),
            })
        })
    }
}
fn label(input: &Input) -> Label {
    let a = &input.a.claim.statement;
    let b = &input.b.claim.statement;
    let both =
        |x: &str, y: &str| (a.contains(x) && b.contains(y)) || (a.contains(y) && b.contains(x));
    if both("permanent internet", "complete offline") {
        return Label::Relation {
            kind: RelationKind::Contradicts,
            direction: Direction::Symmetric,
        };
    }
    if both("optional online sync", "encrypted online sync") {
        return Label::Relation {
            kind: RelationKind::Extends,
            direction: if a.contains("encrypted") {
                Direction::AToB
            } else {
                Direction::BToA
            },
        };
    }
    Label::NO_RELATION
}
struct Semantic<'a> {
    descriptor: crate::graph_v2::classification::Descriptor,
    calls: AtomicUsize,
    during: Option<&'a (dyn Fn() + Send + Sync)>,
    pending: bool,
    failure: Option<Failure>,
}
impl Semantic<'_> {
    fn new(model: &str, reasoning: bool) -> Self {
        Self {
            descriptor: descriptor(model, reasoning, ExecutionMode::Local),
            calls: AtomicUsize::new(0),
            during: None,
            pending: false,
            failure: None,
        }
    }
}
impl Provider for Semantic<'_> {
    fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(during) = self.during {
                during();
            }
            if self.pending {
                std::future::pending::<()>().await;
            }
            if let Some(reason) = self.failure {
                return Err(ProviderFailure {
                    reason,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            let answers: Vec<_> = request
                .inputs
                .iter()
                .map(|input| {
                    answer(
                        input,
                        if self.descriptor.reasoning {
                            label(input)
                        } else {
                            Label::NO_RELATION
                        },
                    )
                })
                .collect();
            Ok(Completion {
                bytes: serde_json::to_vec(&serde_json::json!({"answers":answers})).unwrap(),
                reported_model: "fixture.1".into(),
                input_tokens: Some(15),
                output_tokens: Some(5),
            })
        })
    }
}
fn fixture_policy() -> Policy {
    let mut policy = policy(Semantic::new("one", false).descriptor());
    policy.calibration = None;
    policy
}
fn step(lab: &Lab, project: &str, now: i64, pipeline: &Pipeline<'_>) -> Option<State> {
    run(lab
        .store
        .step_evolution(project, now, pipeline, &AtomicBool::new(false)))
    .unwrap()
}
fn drain(lab: &Lab, project: &str, now: i64, pipeline: &Pipeline<'_>) {
    for _ in 0..20 {
        if step(lab, project, now, pipeline).is_none() {
            return;
        }
    }
    panic!("job intake did not settle");
}
fn active(lab: &Lab, project: &str) -> Vec<Edge> {
    lab.store
        .claim_relation_groups(project, "", 128)
        .unwrap()
        .groups
        .into_iter()
        .flat_map(|g| g.edges)
        .filter(|edge| edge.status == Status::Verified)
        .collect()
}
fn add(lab: &Lab, project: &str, title: &str, body: &str) -> String {
    let id = lab.object(project, "idea", title, body);
    publish(lab, project, &id, ExtractionStatus::Complete);
    id
}
fn revise(lab: &Lab, project: &str, id: &str, body: &str) {
    lab.store
        .update_object(
            id,
            Changes {
                body: Some(body.into()),
                ..Default::default()
            },
        )
        .unwrap();
    publish(lab, project, id, ExtractionStatus::Complete);
}

#[test]
fn event_timeline_scores_incremental_and_fresh_graph_at_every_revision() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    lab.store.enroll_evolution(&project).unwrap();
    let a = lab.object(&project, "idea", "A", "App requires permanent internet.");
    let b = lab.object(
        &project,
        "idea",
        "B",
        "App requires complete offline operation.",
    );
    assert!(lab
        .store
        .current_graph_claims(&project, &a)
        .unwrap()
        .is_none());
    let extractor = Extractor;
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let embed = Embed(identity(0));
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipeline = Pipeline {
        notices: None,
        extractor: Some(&extractor),
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: Some(&embed),
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    drain(&lab, &project, 0, &pipeline);
    for object in [&a, &b] {
        let projection = lab
            .store
            .current_graph_claims(&project, object)
            .unwrap()
            .unwrap();
        assert_eq!(projection.extractor, extractor.version());
        assert_eq!(projection.extraction.status, ExtractionStatus::Complete);
    }
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
        4,
        "both objects and claims were indexed before the initial graph assertion"
    );
    assert!(one.calls.load(Ordering::SeqCst) > 0);
    assert!(two.calls.load(Ordering::SeqCst) > 0);
    let old = active(&lab, &project).pop().unwrap();
    assert_eq!(old.kind, RelationKind::Contradicts);
    let initial_requests = one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst);
    lab.store.enroll_evolution(&project).unwrap();
    assert_eq!(step(&lab, &project, 0, &pipeline), None);
    assert_eq!(
        one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst),
        initial_requests
    );

    revise(&lab, &project, &a, "App requires  permanent internet.");
    drain(&lab, &project, 0, &pipeline);
    let unchanged = active(&lab, &project).pop().unwrap();
    assert_ne!(old.id, unchanged.id);
    assert_eq!(
        lab.store
            .claim_relation_history(&project, &old.id)
            .unwrap()
            .last()
            .unwrap()
            .status,
        Status::Superseded
    );
    assert!(
        serde_json::to_string(&lab.store.evolution_progress(&project).unwrap())
            .unwrap()
            .contains("unchanged")
    );

    revise(
        &lab,
        &project,
        &a,
        "App works offline with optional online sync.",
    );
    drain(&lab, &project, 10, &pipeline);
    assert!(active(&lab, &project).is_empty());
    let history = lab
        .store
        .claim_relation_history(&project, &unchanged.id)
        .unwrap();
    assert_eq!(history.first().unwrap().status, Status::Verified);
    assert_eq!(history.last().unwrap().status, Status::Stale);

    let c = add(&lab, &project, "C", "App adds encrypted online sync.");
    drain(&lab, &project, 20, &pipeline);
    let current = active(&lab, &project);
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].kind, RelationKind::Extends);
    assert_eq!(current[0].endpoints(), (c.as_str(), a.as_str()));
    let p = lab.store.evolution_progress(&project).unwrap();
    let incremental_calls = one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst);
    let mut full_calls = 0;
    for (texts, expected) in [
        (
            vec![
                "App requires permanent internet.",
                "App requires complete offline operation.",
            ],
            Some(RelationKind::Contradicts),
        ),
        (
            vec![
                "App requires  permanent internet.",
                "App requires complete offline operation.",
            ],
            Some(RelationKind::Contradicts),
        ),
        (
            vec![
                "App works offline with optional online sync.",
                "App requires complete offline operation.",
            ],
            None,
        ),
        (
            vec![
                "App works offline with optional online sync.",
                "App requires complete offline operation.",
                "App adds encrypted online sync.",
            ],
            Some(RelationKind::Extends),
        ),
    ] {
        let fresh = Lab::new();
        let id = create(&fresh, 0);
        for (i, text) in texts.iter().enumerate() {
            add(&fresh, &id, &format!("Object {i}"), text);
        }
        fresh.store.enroll_evolution(&id).unwrap();
        let fresh_one = Semantic::new("one", false);
        let fresh_two = Semantic::new("two", true);
        let fresh_pipeline = Pipeline {
            one: &fresh_one,
            two: &fresh_two,
            ..pipeline
        };
        drain(&fresh, &id, 0, &fresh_pipeline);
        assert_eq!(
            active(&fresh, &id)
                .into_iter()
                .map(|edge| edge.kind)
                .collect::<Vec<_>>(),
            expected.into_iter().collect::<Vec<_>>()
        );
        full_calls +=
            fresh_one.calls.load(Ordering::SeqCst) + fresh_two.calls.load(Ordering::SeqCst);
    }
    println!(
        "CG2_P5 {}",
        serde_json::json!({"mode":"scripted","checkpoints":4,"strict_graph_matches":4,
        "stale_current_edges":0,"missed_new_edges":0,"retained_via_revalidation":1,"superseded_historical_edges":1,
        "incremental_classifier_requests":incremental_calls,"full_recompute_classifier_requests":full_calls,
        "cached_pairs":p.recent.iter().map(|job|job.diagnostic.as_ref().map_or(0, |d| d.provider_pairs_cached)).sum::<usize>(),
        "scripted_estimated_semantic_microusd":p.recent.iter().map(|job|job.diagnostic.as_ref().map_or(0, |d| d.estimated_cost_microusd)).sum::<u64>(),
        "system_one_requests":one.calls.load(Ordering::SeqCst),
        "system_two_requests":two.calls.load(Ordering::SeqCst),
        "verified_history_versions":lab.store.query_i64_for_test("SELECT count(*) FROM cg2_relation_history WHERE json_extract(payload, '$.status')='verified'"),
        "provider_spend_usd":0,"live_quality":"NOT_RUN"})
    );
}

#[test]
fn restart_reuses_checkpoint_and_never_resends_unknown_s1_attempt() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("evolution.sqlite");
    let project;
    let one = Semantic {
        pending: true,
        ..Semantic::new("one", false)
    };
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let mut pipeline = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        project = create(&lab, 0);
        add(&lab, &project, "A", "App requires permanent internet.");
        add(
            &lab,
            &project,
            "B",
            "App requires complete offline operation.",
        );
        lab.store.enroll_evolution(&project).unwrap();
        let stop = AtomicBool::new(false);
        assert!(run(async {
            tokio::time::timeout(
                std::time::Duration::from_millis(150),
                lab.store.step_evolution(&project, 0, &pipeline, &stop),
            )
            .await
        })
        .is_err());
        assert_eq!(one.calls.load(Ordering::SeqCst), 1);
        assert_eq!(lab.store.query_i64_for_test("SELECT count(*) FROM cg2_evolution_jobs WHERE state='running' AND plan IS NOT NULL"),1);
        assert!(step(&lab, &project, 0, &pipeline).is_none());
    }
    let lab = Lab {
        store: CaptureStore::open(&path).unwrap(),
    };
    assert_eq!(lab.store.recover_evolution(&project).unwrap(), 1);
    let resumed = Semantic::new("one", false);
    pipeline.one = &resumed;
    assert_eq!(step(&lab, &project, 0, &pipeline), Some(State::Partial));
    assert_eq!(resumed.calls.load(Ordering::SeqCst), 0);
    assert_eq!(active(&lab, &project).len(), 1);
    assert_eq!(
        lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_evolution_attempts WHERE state='interrupted'"
        ),
        1
    );
}

#[test]
fn incomplete_sources_and_unavailable_verifier_preserve_previous_human_intent() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipe = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    drain(&lab, &project, 0, &pipe);
    let old = active(&lab, &project).pop().unwrap();
    let human = lab
        .store
        .review_claim_relation(&project, &old.id, old.version, Review::Confirm)
        .unwrap();
    lab.store
        .update_object(
            &a,
            Changes {
                body: Some("New source, extraction pending.".into()),
                ..Default::default()
            },
        )
        .unwrap();
    publish(&lab, &project, &a, ExtractionStatus::Partial);
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Deferred));
    assert!(active(&lab, &project).is_empty());
    let history = lab.store.claim_relation_history(&project, &old.id).unwrap();
    assert_eq!(history[1].version, human.version);
    let latest = history.last().unwrap();
    assert_eq!(latest.origin, Origin::User);
    assert_eq!(latest.status, Status::ReviewRequired);
    assert_eq!(latest.kind, old.kind);

    revise(
        &lab,
        &project,
        &a,
        "Policy still requires permanent internet.",
    );
    let no_verifier = Pipeline {
        verifier: None,
        ..pipe
    };
    drain(&lab, &project, 10, &no_verifier);
    assert!(active(&lab, &project).is_empty());
    assert_eq!(
        lab.store
            .evolution_impact_page(&project, &a, "", 1)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn move_away_and_back_and_archive_during_verification_fence_publication() {
    for away_back in [true, false] {
        let lab = Lab::new();
        let project = create(&lab, 0);
        let other = create(&lab, 1);
        let a = add(&lab, &project, "A", "App requires permanent internet.");
        add(
            &lab,
            &project,
            "B",
            "App requires complete offline operation.",
        );
        lab.store.enroll_evolution(&project).unwrap();
        lab.store.enroll_evolution(&other).unwrap();
        let one = Semantic::new("one", false);
        let two = Semantic::new("two", true);
        let mutate = || {
            if away_back {
                lab.store.move_knowledge_object(&a, &other).unwrap();
                lab.store.move_knowledge_object(&a, &project).unwrap();
            } else {
                lab.store.archive_project(&project).unwrap();
            }
        };
        let mut judge = Judge::new(Reason::Grounded);
        judge.during = Some(&mutate);
        let policy = fixture_policy();
        let retrieval = Default::default();
        let pipe = Pipeline {
            notices: None,
            extractor: None,
            one: &one,
            two: &two,
            verifier: Some(&judge),
            embedding: None,
            semantic: &policy,
            retrieval: &retrieval,
            cloud_index: None,
        stage: None,
        };
        assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Stale));
        assert!(active(&lab, &project).is_empty());
        assert!(active(&lab, &other).is_empty());
        if away_back {
            publish(&lab, &project, &a, ExtractionStatus::Complete);
        } else {
            lab.store.restore_project(&project).unwrap();
        }
        let safe = Judge::new(Reason::Grounded);
        let pipe = Pipeline {
            verifier: Some(&safe),
            ..pipe
        };
        drain(&lab, &project, 10, &pipe);
        assert_eq!(active(&lab, &project).len(), 1);
        assert_eq!(
            lab.store.graph_embedding(&other).unwrap().unwrap().identity,
            identity(1)
        );
    }
}

#[test]
fn extraction_publication_resumes_and_failed_s2_or_budget_remains_partial() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    lab.object(
        &project,
        "idea",
        "Unindexed A",
        "App requires permanent internet.",
    );
    lab.object(
        &project,
        "idea",
        "Unindexed B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic {
        failure: Some(Failure::Unavailable),
        ..Semantic::new("two", true)
    };
    let judge = Judge::new(Reason::Grounded);
    let extractor = Extractor;
    let retrieval = Default::default();
    let mut policy = fixture_policy();
    policy.max_requests = 2;
    let pipe = Pipeline {
        notices: None,
        extractor: Some(&extractor),
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    drain(&lab, &project, 0, &pipe);
    assert!(active(&lab, &project).is_empty());
    assert!(lab
        .store
        .evolution_progress(&project)
        .unwrap()
        .recent
        .iter()
        .any(|job| job.state == "partial"));
    assert!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_claim_projections")
            >= 2
    );
    assert!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_semantic_runs WHERE requests>2")
            == 0
    );
}

#[test]
fn paused_inbox_cancelled_worker_and_paid_route_do_not_dispatch() {
    let lab = Lab::new();
    let inbox = "00000000-0000-4000-8000-000000000001";
    lab.store.enroll_evolution(inbox).unwrap();
    lab.object(inbox, "idea", "Inbox note", "fixture source");
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipe = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    assert_eq!(step(&lab, inbox, 0, &pipe), Some(State::Blocked));
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "App requires permanent internet.");
    lab.store.enroll_evolution(&project).unwrap();
    assert_eq!(
        run(lab
            .store
            .step_evolution(&project, 0, &pipe, &AtomicBool::new(true)))
        .unwrap(),
        Some(State::Cancelled)
    );
    assert!(lab.store.retry_evolution(&project, &a).unwrap());
    let mut cloud = Semantic::new("one", false);
    cloud.descriptor.mode = ExecutionMode::Cloud;
    assert_eq!(
        step(
            &lab,
            &project,
            0,
            &Pipeline {
                one: &cloud,
                ..pipe
            }
        ),
        Some(State::Blocked)
    );
    assert_eq!(
        one.calls.load(Ordering::SeqCst) + cloud.calls.load(Ordering::SeqCst),
        0
    );
}

#[test]
fn alignment_distinguishes_context_time_negation_and_incomplete_extraction() {
    use crate::graph_v2::claims::{Condition, ConditionKind, TemporalStatus, TimeScope};
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(
        &lab,
        &project,
        "A",
        "Network is required.\nLogging is active.",
    );
    let old = lab
        .store
        .current_graph_claims(&project, &a)
        .unwrap()
        .unwrap()
        .extraction;
    let mut new = old.clone();
    let claim = &mut new.claims[0];
    claim.id = ClaimId("new".into());
    let span = claim.anchors[0].clone();
    claim.conditions.push(Condition {
        kind: ConditionKind::If,
        source: span.clone(),
    });
    assert!(align(Some(&old), Some(&new))
        .iter()
        .any(|a| a.change == Change::Modified));
    new.claims[0].conditions.clear();
    new.claims[0].time = Some(TimeScope {
        source: span,
        status: TemporalStatus::Proposed,
    });
    assert!(align(Some(&old), Some(&new))
        .iter()
        .any(|a| a.change == Change::Modified));
    new.claims[0].time = None;
    new.claims[0].polarity = Polarity::Negative;
    assert!(align(Some(&old), Some(&new))
        .iter()
        .any(|a| a.change == Change::Modified));
    let mut added = new.claims.pop().unwrap();
    added.id = ClaimId("another".into());
    added.subject = "different".into();
    new.claims.push(added);
    let result = align(Some(&old), Some(&new));
    for kind in [Change::Modified, Change::Added, Change::Removed] {
        assert_eq!(result.iter().filter(|row| row.change == kind).count(), 1);
    }
    new.status = ExtractionStatus::Partial;
    assert_eq!(align(Some(&old), Some(&new))[0].change, Change::Incomplete);
}

#[test]
fn migration_and_authoritative_event_rollback_are_atomic() {
    use crate::storage::migrations::*;
    let mut c = Connection::open_in_memory().unwrap();
    migrate_with(&mut c, &STEPS[..16]).unwrap();
    assert!(
        migrate_with_fault_for_test(&mut c, &STEPS, 17, MigrationFaultPoint::AfterVersionBump)
            .is_err()
    );
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        16
    );
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='cg2_evolution_sources'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "Current revision.");
    lab.store.enroll_evolution(&project).unwrap();
    let before = lab.store.evolution_progress(&project).unwrap().events;
    lab.store.connection.lock().unwrap().execute_batch("CREATE TEMP TRIGGER fail_evolution BEFORE UPDATE ON cg2_evolution_sources BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    assert!(lab
        .store
        .update_object(
            &a,
            Changes {
                body: Some("Cannot commit".into()),
                ..Default::default()
            }
        )
        .is_err());
    assert_eq!(
        lab.store.evolution_progress(&project).unwrap().events,
        before
    );
}

#[test]
fn archive_and_restore_reverify_same_claim_ids_and_publish_job_notice() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let embed = Embed(identity(0));
    let policy = fixture_policy();
    let retrieval = Default::default();
    let (sender, mut receiver) = tokio::sync::broadcast::channel(32);
    let pipe = Pipeline {
        notices: Some(&sender),
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: Some(&embed),
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    drain(&lab, &project, 0, &pipe);
    let old = active(&lab, &project).pop().unwrap();
    let notice = receiver.try_recv().unwrap();
    let progress = lab.store.evolution_progress(&project).unwrap();
    assert!(progress.recent.iter().any(|job| job.id == notice.job));
    assert_eq!(notice.project, project);

    lab.store.archive_project(&project).unwrap();
    drain(&lab, &project, 10, &pipe);
    assert!(active(&lab, &project).is_empty());
    lab.store.restore_project(&project).unwrap();
    drain(&lab, &project, 20, &pipe);
    let restored = active(&lab, &project).pop().unwrap();
    assert_eq!(old.id, restored.id);
    assert!(restored.version > old.version);
    assert_ne!(
        restored.observation.input.project_epoch,
        old.observation.input.project_epoch
    );
}

#[test]
fn p4_write_fault_preserves_pending_attempt_and_retry_becomes_partial() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "App requires permanent internet.");
    let b = add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipe = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    lab.store.connection.lock().unwrap().execute_batch("CREATE TEMP TRIGGER fail_p5_p4 BEFORE INSERT ON cg2_relation_history BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Failed));
    let completed = lab.store.evolution_progress(&project).unwrap().recent;
    let focus = completed[0].event.object.as_str();
    assert!(focus == a || focus == b);
    assert!(active(&lab, &project).is_empty());
    assert_eq!(
        lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_verification_attempts WHERE state='pending'"
        ),
        1
    );
    lab.store
        .connection
        .lock()
        .unwrap()
        .execute_batch("DROP TRIGGER fail_p5_p4")
        .unwrap();
    assert!(lab.store.retry_evolution(&project, focus).unwrap());
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Partial));
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts"),
        1
    );
    assert!(active(&lab, &project).is_empty());
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Partial));
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts"),
        1
    );
    assert!(active(&lab, &project).is_empty());
}

#[test]
fn two_concurrent_revisions_coalesce_and_never_publish_old_relation() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let mutate = || {
        revise(&lab, &project, &a, "Intermediate revision.");
        revise(
            &lab,
            &project,
            &a,
            "App works offline with optional online sync.",
        );
    };
    let one = Semantic {
        during: Some(&mutate),
        ..Semantic::new("one", false)
    };
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipe = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Stale));
    assert!(active(&lab, &project).is_empty());
    let resumed = Semantic::new("one", false);
    drain(
        &lab,
        &project,
        10,
        &Pipeline {
            one: &resumed,
            ..pipe
        },
    );
    assert!(active(&lab, &project).is_empty());
    let progress = lab.store.evolution_progress(&project).unwrap();
    assert!(progress
        .recent
        .iter()
        .any(|job| job.event.coalesced >= 2));
}

#[test]
fn human_rejection_survives_unchanged_replay_and_changed_source_review() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let a = add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let policy = fixture_policy();
    let retrieval = Default::default();
    let pipe = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: None,
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    assert_eq!(step(&lab, &project, 0, &pipe), Some(State::Partial));
    let old = active(&lab, &project).pop().unwrap();
    let rejected = lab
        .store
        .review_claim_relation(&project, &old.id, old.version, Review::Reject)
        .unwrap();
    let calls = one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst);
    drain(&lab, &project, 0, &pipe);
    assert_eq!(
        calls,
        one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst)
    );
    revise(
        &lab,
        &project,
        &a,
        "A new network policy requires permanent internet.",
    );
    drain(&lab, &project, 10, &pipe);
    assert!(active(&lab, &project).is_empty());
    let records = lab
        .store
        .evolution_impact_page(&project, &a, "", 128)
        .unwrap();
    assert!(records.iter().any(|edge| edge.id == old.id
        && edge.version == rejected.version
        && edge.origin == Origin::User
        && edge.status == Status::Rejected));
    assert!(records
        .iter()
        .any(|edge| edge.status == Status::ReviewRequired
            && edge.reason == Reason::PriorHumanRejection));
}

#[test]
fn resolved_negative_is_reclassified_when_another_job_uses_a_new_policy() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    add(&lab, &project, "A", "The cabinet contains ceramic tiles.");
    add(&lab, &project, "B", "The printer contains ink.");
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let policy = fixture_policy();
    let embedding = Embed(identity(0));
    let retrieval = Default::default();
    let pipeline = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: None,
        embedding: Some(&embedding),
        semantic: &policy,
        retrieval: &retrieval,
        cloud_index: None,
        stage: None,
    };
    assert!(step(&lab, &project, 0, &pipeline).is_some());
    assert_eq!(one.calls.load(Ordering::SeqCst), 1);
    let mut changed = policy.clone();
    changed.version = "changed-policy.1".into();
    assert!(step(
        &lab,
        &project,
        0,
        &Pipeline {
            semantic: &changed,
            ..pipeline
        }
    )
    .is_some());
    assert_eq!(one.calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_evolution_pairs"),
        1
    );
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_semantic_runs"),
        2
    );
}

#[test]
fn graph_application_projects_current_claims_directions_evidence_and_history() {
    let lab = Lab::new();
    let empty = lab.project("Empty project");
    let before = serde_json::to_value(lab.store.app_graph_page(&empty, Some(""), Some("")).unwrap()).unwrap();
    assert_eq!(before["nodes"], serde_json::json!([]));
    let project = lab.store.create_graph_project("Field notebook", &identity(0), false).unwrap().id;
    let a = lab.object(&project, "idea", "Connectivity requirement", "The app requires permanent internet.");
    lab.object(&project, "idea", "Offline requirement", "The app requires complete offline operation.");
    lab.object(&project, "idea", "Sync architecture", "The app provides optional online sync.");
    lab.object(&project, "idea", "Sync security", "The app provides optional online sync with encrypted online sync.");
    lab.object(&project, "idea", "Архив на проекта", "Архивът пази копие на решенията за проекта.");
    lab.store.enroll_evolution(&project).unwrap();

    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let pipeline = Pipeline {
        notices: None, extractor: Some(&Extractor), one: &one, two: &two, verifier: Some(&judge),
        embedding: Some(&Embed(identity(0))), semantic: &fixture_policy(), retrieval: &Default::default(),
        cloud_index: None, stage: None,
    };
    drain(&lab, &project, 0, &pipeline);
    drain(&lab, &project, 20, &pipeline);
    let graph = |project| serde_json::to_value(lab.store.app_graph_page(project, Some(""), Some("")).unwrap()).unwrap();
    let payload = graph(&project);
    assert_eq!(payload["nodes"].as_array().unwrap().len(), 5);
    let edges = payload["relations"].as_array().unwrap();
    let contradicts = edges.iter().find(|edge| edge["kind"] == "contradicts").unwrap();
    assert_eq!(contradicts["direction"], "symmetric");
    assert_eq!(contradicts["status"], "verified");
    assert_eq!(contradicts["evidence"].as_array().unwrap().len(), 2);
    assert!(edges.iter().any(|edge| edge["kind"] == "extends" && edge["direction"] != "symmetric"));
    let id = contradicts["id"].as_str().unwrap();
    assert!(lab.store.app_graph_history(&empty, id, None).unwrap().is_empty());
    assert!(graph(&empty)["relations"].as_array().unwrap().is_empty());

    // An optional export uses only the real fixture pipeline's persisted graph.
    if let Some(export) = std::env::var_os("ARTHUR_CG2_FIXTURE_EXPORT") {
        let root = std::path::PathBuf::from(export);
        assert!(root.is_absolute() && !root.exists());
        std::fs::create_dir(&root).unwrap();
        lab.store.set_active_project(&project).unwrap();
        lab.store.connection.lock().unwrap().execute("VACUUM INTO ?1", [root.join("arthur.db").to_str().unwrap()]).unwrap();
        crate::providers::ai_config::AiConfigStore::new(root.join("ai/config.json")).set_setup_completed(true).unwrap();
    }

    revise(&lab, &project, &a, "The app can operate without a connection.");
    let after = graph(&project);
    let obsolete = after["relations"].as_array().unwrap().iter().find(|edge| edge["id"] == id).unwrap();
    assert_eq!(obsolete["status"], "stale");
    lab.store.move_knowledge_object(&a, &empty).unwrap();
    assert!(!graph(&project)["relations"].as_array().unwrap().iter().any(|edge| edge["id"] == id));
    assert!(lab.store.app_graph_history(&project, id, None).unwrap().is_empty());
}


#[cfg(feature = "cg2-ui-fixture")]
#[test]
#[ignore = "seeds the isolated local app profile for the UI journey"]
fn export_graph_application_journey() {
    let root = std::path::PathBuf::from(std::env::var_os("ARTHUR_CG2_FIXTURE_EXPORT").unwrap());
    assert!(root.is_absolute() && !root.exists());
    assert_eq!(root.file_name().and_then(|s| s.to_str()), Some("dev.kaloyan.arthur.cg2journey"));
    std::fs::create_dir(&root).unwrap();
    let lab = Lab { store: CaptureStore::open(&root.join("arthur.db")).unwrap() };
    let project = lab.store.create_graph_project("Ceramic catalogue", &identity(2), true).unwrap().id;
    let a = lab.object(&project, "idea", "Catalogue entry", "The ceramic tile is blue.");
    let b = lab.object(&project, "note", "Inspection note", "The ceramic tile is blue.");
    crate::graph::create_manual_relation(&lab.store, crate::storage::relation_store::NewRelation {
        kind: "related_to".into(), source_object_id: a, target_object_id: b,
    }).unwrap();
    lab.store.set_active_project(&project).unwrap();
    crate::providers::ai_config::AiConfigStore::new(root.join("ai/config.json")).set_setup_completed(true).unwrap();
    use crate::providers::{credentials::ApiKey, secrets::{FileSecretStore, SecretStore}, registry::ProviderId};
    let secrets = FileSecretStore::new(root.join("credentials"));
    for provider in [ProviderId::Drex, ProviderId::OpenAi] {
        secrets.set(provider, &ApiKey::parse("cg2-loopback-fixture").unwrap()).unwrap();
    }
}

#[test]
fn arthurlabs_sized_queue_retains_work_between_batches_without_dispatch() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    for n in 0..40 {
        lab.object(&project, "idea", &format!("Queue source {n}"), "A pending source revision.");
    }
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let semantic = fixture_policy();
    let pipeline = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &semantic,
        retrieval: &Default::default(),
        cloud_index: None,
        stage: None,
    };
    let stopped = AtomicBool::new(true);
    let result = run(lab.store.step_evolution(&project, 0, &pipeline, &stopped)).unwrap();
    assert_eq!(result, Some(State::Cancelled));
    assert_eq!(lab.store.evolution_progress(&project).unwrap().dirty_sources, 39);
    lab.store.resume_cancelled_evolution(&project).unwrap();
    assert_eq!(lab.store.evolution_progress(&project).unwrap().dirty_sources, 40);

    for batch in 1..=5 {
        for _ in 0..8 {
            assert_eq!(step(&lab, &project, 0, &pipeline), Some(State::Deferred));
        }
        let progress = lab.store.evolution_progress(&project).unwrap();
        assert_eq!(progress.jobs["deferred"], batch * 8);
        let next = lab.store.app_graph_next_work(&project).unwrap().unwrap();
        assert_eq!(next, if batch < 5 { 0 } else { 2 });
    }
    while let Some(next) = lab.store.app_graph_next_work(&project).unwrap() {
        assert_eq!(step(&lab, &project, next, &pipeline), Some(State::Deferred));
    }
    let progress = lab.store.evolution_progress(&project).unwrap();
    assert_eq!(progress.dirty_sources, 0);
    assert_eq!(progress.incomplete_sources, 40);
    assert_eq!(progress.sources_without_complete_claims, 40);
    assert!(!progress.can_resume);
    assert!(lab.store.app_graph_current_incomplete(&project).unwrap());
    lab.store.grant_app_graph(&project, "openai", true).unwrap();
    assert!(lab.store.app_graph_provider_changed(&project, "opencode").unwrap());
    lab.store.grant_app_graph(&project, "opencode", true).unwrap();
    assert!(!lab.store.app_graph_provider_changed(&project, "opencode").unwrap());
    assert_eq!(lab.store.evolution_progress(&project).unwrap().dirty_sources, 40);
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
    assert!(lab.store.claim_relation_groups(&project, "", 128).unwrap().groups.is_empty());
}

#[test]
fn app_worker_prioritizes_pending_extraction_over_classification() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let indexed = lab.object(&project, "idea", "Already extracted", "A grounded observation.");
    let pending = lab.object(&project, "idea", "Pending source", "A second observation.");
    lab.store.enroll_evolution(&project).unwrap();
    publish(&lab, &project, &indexed, ExtractionStatus::Complete);
    let lease = lab.store.claim_evolution(&project, 0, true).unwrap().unwrap();
    assert_eq!(lease.event.object, pending);
}

#[test]
fn only_confirmed_old_muse_truncations_are_requeued() {
    struct CappedMuse;
    impl ClaimExtractor for CappedMuse {
        fn version(&self) -> &str { crate::providers::graph_app::CAPPED_MUSE_EXTRACTOR }
        fn extract<'a>(&'a self, snapshot: &'a Snapshot) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>> {
            Box::pin(async move {
                Err(ExtractionFailure::Provider(if snapshot.title == "Truncated" { Failure::Truncated } else { Failure::UnknownAttempt }))
            })
        }
    }
    let lab = Lab::new();
    let project = create(&lab, 0);
    let truncated = lab.object(&project, "idea", "Truncated", "A long extraction.");
    lab.object(&project, "idea", "Unknown", "An interrupted extraction.");
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let pipeline = Pipeline {
        notices: None, extractor: Some(&CappedMuse), one: &one, two: &two, verifier: None,
        embedding: None, semantic: &fixture_policy(), retrieval: &Default::default(), cloud_index: None, stage: None,
    };
    for _ in 0..10 {
        let Some(next) = lab.store.app_graph_next_work(&project).unwrap() else { break };
        assert!(step(&lab, &project, next, &pipeline).is_some());
    }
    assert_eq!(lab.store.app_graph_next_work(&project).unwrap(), None);
    assert_eq!(lab.store.truncated_muse_sources(&project).unwrap(), BTreeSet::from([truncated]));
    lab.store.resume_truncated_muse(&project).unwrap();
    assert_eq!(lab.store.evolution_progress(&project).unwrap().dirty_sources, 1);
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
}
