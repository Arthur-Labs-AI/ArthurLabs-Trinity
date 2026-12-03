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
    if both(
        "The control plane should assign one owner",
        "контролният слой определя само един отговорник",
    ) {
        return Label::Relation {
            kind: RelationKind::Duplicates,
            direction: Direction::Symmetric,
        };
    }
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
                reported_model: self
                    .descriptor
                    .revision
                    .clone()
                    .unwrap_or_else(|| self.descriptor.model.clone()),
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
        .filter(|edge| matches!(edge.status, Status::Verified | Status::Suggested))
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
        Status::Stale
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
    assert_eq!(history.first().unwrap().status, Status::Suggested);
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
    assert!(progress.recent.iter().any(|job| job.event.coalesced >= 2));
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
    let before = serde_json::to_value(
        lab.store
            .app_graph_page(&empty, Some(""), Some(""))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(before["nodes"], serde_json::json!([]));
    let project = lab
        .store
        .create_graph_project("Field notebook", &identity(0), false)
        .unwrap()
        .id;
    let a = lab.object(
        &project,
        "idea",
        "Connectivity requirement",
        "The app requires permanent internet.",
    );
    lab.object(
        &project,
        "idea",
        "Offline requirement",
        "The app requires complete offline operation.",
    );
    lab.object(
        &project,
        "idea",
        "Sync architecture",
        "The app provides optional online sync.",
    );
    lab.object(
        &project,
        "idea",
        "Sync security",
        "The app provides optional online sync with encrypted online sync.",
    );
    lab.object(
        &project,
        "idea",
        "Архив на проекта",
        "Архивът пази копие на решенията за проекта.",
    );
    lab.store.enroll_evolution(&project).unwrap();

    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let judge = Judge::new(Reason::Grounded);
    let pipeline = Pipeline {
        notices: None,
        extractor: Some(&Extractor),
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: Some(&Embed(identity(0))),
        semantic: &fixture_policy(),
        retrieval: &Default::default(),
        cloud_index: None,
        stage: None,
    };
    drain(&lab, &project, 0, &pipeline);
    drain(&lab, &project, 20, &pipeline);
    let graph = |project| {
        serde_json::to_value(
            lab.store
                .app_graph_page(project, Some(""), Some(""))
                .unwrap(),
        )
        .unwrap()
    };
    let payload = graph(&project);
    assert_eq!(payload["nodes"].as_array().unwrap().len(), 5);
    let edges = payload["relations"].as_array().unwrap();
    let contradicts = edges
        .iter()
        .find(|edge| edge["kind"] == "contradicts")
        .unwrap();
    assert_eq!(contradicts["direction"], "symmetric");
    assert_eq!(contradicts["status"], "suggested");
    assert_eq!(contradicts["reason"], "ambiguous_primary");
    assert_eq!(contradicts["evidence"].as_array().unwrap().len(), 2);
    assert!(edges
        .iter()
        .any(|edge| edge["kind"] == "extends" && edge["direction"] != "symmetric"));
    let id = contradicts["id"].as_str().unwrap();
    assert!(lab
        .store
        .app_graph_history(&empty, id, None)
        .unwrap()
        .is_empty());
    assert!(graph(&empty)["relations"].as_array().unwrap().is_empty());

    // An optional export uses only the real fixture pipeline's persisted graph.
    if let Some(export) = std::env::var_os("ARTHUR_CG2_FIXTURE_EXPORT") {
        let root = std::path::PathBuf::from(export);
        assert!(root.is_absolute() && !root.exists());
        std::fs::create_dir(&root).unwrap();
        lab.store.set_active_project(&project).unwrap();
        lab.store
            .connection
            .lock()
            .unwrap()
            .execute("VACUUM INTO ?1", [root.join("arthur.db").to_str().unwrap()])
            .unwrap();
        crate::providers::ai_config::AiConfigStore::new(root.join("ai/config.json"))
            .set_setup_completed(true)
            .unwrap();
    }

    revise(
        &lab,
        &project,
        &a,
        "The app can operate without a connection.",
    );
    let after = graph(&project);
    let obsolete = after["relations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["id"] == id)
        .unwrap();
    assert_eq!(obsolete["status"], "stale");
    lab.store.move_knowledge_object(&a, &empty).unwrap();
    assert!(!graph(&project)["relations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["id"] == id));
    assert!(lab
        .store
        .app_graph_history(&project, id, None)
        .unwrap()
        .is_empty());
}

#[cfg(feature = "cg2-ui-fixture")]
#[test]
#[ignore = "seeds the isolated local app profile for the UI journey"]
fn export_graph_application_journey() {
    let root = std::path::PathBuf::from(std::env::var_os("ARTHUR_CG2_FIXTURE_EXPORT").unwrap());
    assert!(root.is_absolute() && !root.exists());
    assert_eq!(
        root.file_name().and_then(|s| s.to_str()),
        Some("dev.kaloyan.arthur.cg2journey")
    );
    std::fs::create_dir(&root).unwrap();
    let lab = Lab {
        store: CaptureStore::open(&root.join("arthur.db")).unwrap(),
    };
    let project = lab
        .store
        .create_graph_project("Ceramic catalogue", &identity(2), true)
        .unwrap()
        .id;
    let a = lab.object(
        &project,
        "idea",
        "Catalogue entry",
        "The ceramic tile is blue.",
    );
    let b = lab.object(
        &project,
        "note",
        "Inspection note",
        "The ceramic tile is blue.",
    );
    crate::graph::create_manual_relation(
        &lab.store,
        crate::storage::relation_store::NewRelation {
            kind: "related_to".into(),
            source_object_id: a,
            target_object_id: b,
        },
    )
    .unwrap();
    lab.store.set_active_project(&project).unwrap();
    crate::providers::ai_config::AiConfigStore::new(root.join("ai/config.json"))
        .set_setup_completed(true)
        .unwrap();
    use crate::providers::{
        credentials::ApiKey,
        registry::ProviderId,
        secrets::{FileSecretStore, SecretStore},
    };
    let secrets = FileSecretStore::new(root.join("credentials"));
    for provider in [ProviderId::Drex, ProviderId::OpenAi] {
        secrets
            .set(provider, &ApiKey::parse("cg2-loopback-fixture").unwrap())
            .unwrap();
    }
}

#[cfg(feature = "cg2-ui-fixture")]
#[test]
#[ignore = "seeds the isolated local app profile for the CGv2.5 UI journey"]
fn export_cg25_application_journey() {
    // Deterministic synthetic corpus shared with tools/cg2_ui_fixture.py --cg25. No provider is called.
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../tools/cg25_fixture_corpus.json"
    ))
    .unwrap();
    let root = std::path::PathBuf::from(std::env::var_os("ARTHUR_CG25_FIXTURE_EXPORT").unwrap());
    assert!(root.is_absolute() && !root.exists());
    assert_eq!(
        root.file_name().and_then(|s| s.to_str()),
        Some("dev.kaloyan.arthur.cg2journey")
    );
    std::fs::create_dir(&root).unwrap();
    let lab = Lab {
        store: CaptureStore::open(&root.join("arthur.db")).unwrap(),
    };
    let project = lab
        .store
        .create_graph_project(corpus["project"].as_str().unwrap(), &identity(2), true)
        .unwrap()
        .id;
    for idea in corpus["ideas"].as_array().unwrap() {
        lab.object(
            &project,
            idea["kind"].as_str().unwrap(),
            idea["title"].as_str().unwrap(),
            idea["body"].as_str().unwrap(),
        );
    }
    lab.store.set_active_project(&project).unwrap();
    // CGv2.5 is enabled per project through the same owner-controlled diagnostic config the app reads.
    // `ARTHUR_CG25_FIXTURE_FLAGS` overrides the flags (for the rollback runs); absent means the corpus flags.
    let flags = match std::env::var("ARTHUR_CG25_FIXTURE_FLAGS") {
        Ok(text) if !text.is_empty() => serde_json::from_str(&text).unwrap(),
        _ => corpus["flags"].clone(),
    };
    let config = serde_json::json!({"version":1,"projects":{project.clone():{
        "language_provider":"openai","unlimited":false,"cg25":flags}}});
    std::fs::write(
        root.join("graph-diagnostic-config.json"),
        serde_json::to_vec_pretty(&config).unwrap(),
    )
    .unwrap();
    crate::providers::ai_config::AiConfigStore::new(root.join("ai/config.json"))
        .set_setup_completed(true)
        .unwrap();
    use crate::providers::{
        credentials::ApiKey,
        registry::ProviderId,
        secrets::{FileSecretStore, SecretStore},
    };
    let secrets = FileSecretStore::new(root.join("credentials"));
    for provider in [ProviderId::Drex, ProviderId::OpenAi] {
        secrets
            .set(provider, &ApiKey::parse("cg2-loopback-fixture").unwrap())
            .unwrap();
    }
}

#[test]
fn arthurlabs_sized_queue_retains_work_between_batches_without_dispatch() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    for n in 0..40 {
        lab.object(
            &project,
            "idea",
            &format!("Queue source {n}"),
            "A pending source revision.",
        );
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
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        39
    );
    lab.store.resume_cancelled_evolution(&project).unwrap();
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        40
    );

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
    assert!(lab
        .store
        .app_graph_provider_changed(&project, "opencode")
        .unwrap());
    lab.store
        .grant_app_graph(&project, "opencode", true)
        .unwrap();
    assert!(!lab
        .store
        .app_graph_provider_changed(&project, "opencode")
        .unwrap());
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        40
    );
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
    assert!(lab
        .store
        .claim_relation_groups(&project, "", 128)
        .unwrap()
        .groups
        .is_empty());
}

#[test]
fn app_worker_prioritizes_pending_extraction_over_classification() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let indexed = lab.object(
        &project,
        "idea",
        "Already extracted",
        "A grounded observation.",
    );
    let pending = lab.object(&project, "idea", "Pending source", "A second observation.");
    lab.store.enroll_evolution(&project).unwrap();
    publish(&lab, &project, &indexed, ExtractionStatus::Complete);
    let lease = lab
        .store
        .claim_evolution(&project, 0, true, 1)
        .unwrap()
        .unwrap();
    assert_eq!(lease.event.object, pending);
}

#[test]
fn only_confirmed_old_muse_truncations_are_requeued() {
    struct CappedMuse;
    impl ClaimExtractor for CappedMuse {
        fn version(&self) -> &str {
            crate::providers::graph_app::CAPPED_MUSE_EXTRACTOR
        }
        fn extract<'a>(
            &'a self,
            snapshot: &'a Snapshot,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>>
        {
            Box::pin(async move {
                Err(ExtractionFailure::Provider(
                    if snapshot.title == "Truncated" {
                        Failure::Truncated
                    } else {
                        Failure::UnknownAttempt
                    },
                ))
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
        notices: None,
        extractor: Some(&CappedMuse),
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &fixture_policy(),
        retrieval: &Default::default(),
        cloud_index: None,
        stage: None,
    };
    for _ in 0..10 {
        let Some(next) = lab.store.app_graph_next_work(&project).unwrap() else {
            break;
        };
        assert!(step(&lab, &project, next, &pipeline).is_some());
    }
    assert_eq!(lab.store.app_graph_next_work(&project).unwrap(), None);
    assert_eq!(
        lab.store.truncated_muse_sources(&project).unwrap(),
        BTreeSet::from([truncated])
    );
    lab.store.resume_truncated_muse(&project).unwrap();
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        1
    );
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
    assert_eq!(two.calls.load(Ordering::SeqCst), 0);
}

struct PlaygroundExtractor;
impl ClaimExtractor for PlaygroundExtractor {
    fn version(&self) -> &str {
        "playground-multiclaim-fixture"
    }
    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>> {
        Box::pin(async move {
            let mut result = extraction(snapshot, ExtractionStatus::Complete);
            let template = result.claims[0].clone();
            let mut offset = 0;
            result.claims = snapshot
                .body
                .split_inclusive(". ")
                .enumerate()
                .map(|(index, sentence)| {
                    let start = offset;
                    offset += sentence.len();
                    let quote = sentence.trim_end_matches(' ');
                    Claim {
                        id: ClaimId(format!("sentence-{index}")),
                        statement: quote.into(),
                        anchors: vec![Span {
                            field: Field::Body,
                            start_utf8: start,
                            end_utf8: start + quote.len(),
                            quote: quote.into(),
                        }],
                        ..template.clone()
                    }
                })
                .collect();
            Ok(result)
        })
    }
}

struct PlaygroundEmbed(EmbeddingIdentity);
impl embedding::Provider for PlaygroundEmbed {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.0
    }
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<embedding::Batch, embedding::Failure>>
    {
        Box::pin(async move {
            // A deterministic retrieval fixture, not a semantic quality measurement.
            let inputs = texts
                .iter()
                .map(|text| {
                    let equivalent = text.contains("The control plane should assign one owner")
                        || text.contains("контролният слой определя само един отговорник");
                    let mut vector = vec![0.0; self.0.dimensions as usize];
                    vector[usize::from(!equivalent)] = 1.0;
                    Some(vector)
                })
                .collect();
            Ok(embedding::Batch {
                provider: self.0.provider.clone(),
                model: self.0.model.clone(),
                model_revision: self.0.revision.clone(),
                inputs,
                input_tokens: Some(10),
            })
        })
    }
}

struct PlaygroundJudge<'a> {
    descriptor: crate::graph_v2::classification::Descriptor,
    inner: Judge<'a>,
}
impl Verifier for PlaygroundJudge<'_> {
    fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
        &self.descriptor
    }
    fn qualified_for(&self, policy: &str) -> bool {
        matches!(
            policy,
            crate::graph_v2::verification::LUNA_DIAGNOSTIC_POLICY
                | crate::graph_v2::verification::MUSE_DIAGNOSTIC_POLICY
        )
    }
    fn assess<'a>(
        &'a self,
        request: &'a crate::graph_v2::verification::Request,
    ) -> crate::graph_v2::verification::VerificationFuture<'a> {
        Box::pin(async move {
            let mut result = self.inner.assess(request).await?;
            result.reported_model = self.descriptor.model.clone();
            Ok(result)
        })
    }
}

#[test]
fn full_playground_indexes_before_discovery_across_batches_and_restart() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("arthur.db");
    let lab = Lab {
        store: CaptureStore::open(&path).unwrap(),
    };
    let project = super::super::arthurlabs_playground::prepare(&lab.store, "CGv2 offline audit");
    let identity = lab
        .store
        .graph_embedding(&project)
        .unwrap()
        .unwrap()
        .identity;
    // Native permission, no network probe or production profile mutation.
    let config = lab.store.graph_embedding(&project).unwrap().unwrap();
    lab.store
        .set_graph_embedding_state(
            &project,
            &config,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    lab.store.enroll_evolution(&project).unwrap();
    lab.store.grant_app_graph(&project, "openai", true).unwrap();
    let check_prepared = || {
        assert_eq!(lab.store.query_i64_for_test("SELECT count(*) FROM cg2_claim_projections WHERE json_extract(payload,'$.status')='complete'"), 40);
        assert!(
            lab.store.query_i64_for_test(
                "SELECT sum(json_array_length(payload,'$.claims')) FROM cg2_claim_projections"
            ) > 40
        );
        assert_eq!(lab.store.query_i64_for_test("SELECT count(DISTINCT object_id) FROM cg2_embeddings WHERE claim_id<>'' AND vector IS NOT NULL"), 40);
    };
    use crate::graph_v2::app_usage::StepUsage;
    use crate::providers::{
        ai::AiService, ai_config::AiConfigStore, graph_app::Providers,
        secrets::tests::MemorySecretStore,
    };
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        std::sync::Arc::new(MemorySecretStore::default()),
        None,
    );
    let configured = Providers::new(
        &ai,
        &std::sync::Arc::new(StepUsage::new(120_000, 128)),
        "openai",
    )
    .unwrap();
    // Script provider replies behind the frozen descriptors. No HTTP or credentials are used.
    let one = Semantic {
        descriptor: configured.one.descriptor().clone(),
        during: Some(&check_prepared),
        ..Semantic::new("one", false)
    };
    let two = Semantic {
        descriptor: configured.two.descriptor().clone(),
        ..Semantic::new("two", true)
    };
    let judge = PlaygroundJudge {
        descriptor: configured.verifier.descriptor().clone(),
        inner: Judge::new(Reason::Grounded),
    };
    let mut semantic = fixture_policy();
    semantic.version = crate::graph_v2::classification::APP_DIAGNOSTIC_ROUTING.into();
    semantic.max_cost_microusd = 100_000;
    semantic.max_requests = 64;
    let pipeline = Pipeline {
        notices: None,
        extractor: Some(&PlaygroundExtractor),
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: Some(&PlaygroundEmbed(identity)),
        semantic: &semantic,
        retrieval: &Default::default(),
        stage: None,
        cloud_index: Some(IndexBudget {
            max_objects: 1,
            max_requests: 2,
            max_input_tokens: 24_576,
            max_cost_microusd: Some(10_000),
            rate: Some(20_000),
        }),
    };
    let mut steps: usize = 0;
    while let Some(due) = lab.store.app_graph_next_work(&project).unwrap() {
        assert!(steps < 400, "queue failed to settle");
        assert!(step(&lab, &project, due, &pipeline).is_some());
        steps += 1;
        if steps == 8 {
            let stopped = AtomicBool::new(true);
            assert_eq!(
                run(lab.store.step_evolution(&project, due, &pipeline, &stopped)).unwrap(),
                Some(State::Cancelled)
            );
            lab.store.resume_cancelled_evolution(&project).unwrap();
            let checkpoint = CaptureStore::open(&path).unwrap();
            assert!(
                checkpoint
                    .evolution_progress(&project)
                    .unwrap()
                    .dirty_sources
                    > 0
            );
        }
    }
    check_prepared();
    assert!(
        steps >= 120,
        "must exercise extraction, indexing, and discovery batches"
    );
    assert!(one.calls.load(Ordering::SeqCst) > 0);
    let progress = lab.store.evolution_progress(&project).unwrap();
    assert_eq!(progress.dirty_sources, 0);
    assert_eq!(progress.review_only_sources, 0);
    // Bounded candidate coverage may be partial; it must never conceal missing vectors.
    for entry in &progress.recent {
        if let Some(coverage) = entry.diagnostic.as_ref().and_then(|d| d.coverage.as_ref()) {
            assert_eq!(coverage.missing_vectors, 0);
            assert!(!coverage.partial_claims);
        }
    }
    let page = serde_json::to_value(
        lab.store
            .app_graph_page(&project, Some(""), Some(""))
            .unwrap(),
    )
    .unwrap();
    assert!(
        page["relations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["kind"] == "duplicates"
                && edge["status"] == "suggested"
                && edge["diagnostic"] == true),
        "the scripted bilingual equivalent must exercise diagnostic P4 and persist as Suggested"
    );
    let suggested = page["relations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["status"] == "suggested")
        .unwrap();
    let edge_id = suggested["id"].as_str().unwrap().to_string();
    let changed_object = suggested["sourceObjectId"].as_str().unwrap().to_string();
    let unrelated: Vec<_> = lab
        .store
        .list_knowledge_objects_in(Some(&project))
        .unwrap()
        .into_iter()
        .filter(|object| object.id != changed_object)
        .take(2)
        .collect();
    let manual = crate::graph::create_manual_relation(
        &lab.store,
        crate::storage::relation_store::NewRelation {
            kind: "related_to".into(),
            source_object_id: unrelated[0].id.clone(),
            target_object_id: unrelated[1].id.clone(),
        },
    )
    .unwrap();
    let jobs = lab
        .store
        .query_i64_for_test("SELECT count(*) FROM cg2_evolution_jobs");
    drop(pipeline);
    drop(one);
    drop(lab);
    let reopened = CaptureStore::open(&path).unwrap();
    reopened.recover_evolution(&project).unwrap();
    assert!(reopened.app_graph_next_work(&project).unwrap().is_none());
    assert_eq!(
        reopened.query_i64_for_test("SELECT count(*) FROM cg2_evolution_jobs"),
        jobs
    );
    assert_eq!(
        reopened
            .list_knowledge_objects_in(Some(&project))
            .unwrap()
            .len(),
        40
    );
    let persisted =
        serde_json::to_value(reopened.app_graph_page(&project, None, Some("")).unwrap()).unwrap();
    assert!(persisted["relations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["id"] == edge_id && edge["status"] == "suggested"));
    reopened
        .update_object(
            &changed_object,
            Changes {
                body: Some("An edited source revision.".into()),
                ..Default::default()
            },
        )
        .unwrap();
    drop(reopened);
    let restarted = CaptureStore::open(&path).unwrap();
    let after =
        serde_json::to_value(restarted.app_graph_page(&project, None, Some("")).unwrap()).unwrap();
    assert!(after["relations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["id"] == edge_id && edge["status"] == "stale"));
    assert!(restarted
        .project_graph(&project)
        .unwrap()
        .relations
        .iter()
        .any(|edge| edge.id == manual.id));
    println!("full playground: {steps} steps, {} batches, 40 sources with multiple claims indexed; cancel/resume, restart, Suggested, revision invalidation, manual preservation passed", steps.div_ceil(8));
}

#[test]
fn exhausted_source_does_not_stop_intake_of_other_queued_sources() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    lab.object(&project, "idea", "First", "First source.");
    lab.object(&project, "idea", "Second", "Second source.");
    lab.store.enroll_evolution(&project).unwrap();
    let lease = lab
        .store
        .claim_evolution(&project, 0, false, 1)
        .unwrap()
        .unwrap();
    lab.store
        .finish_evolution(
            &lease,
            0,
            State::Deferred,
            Diagnostic::default(),
            None,
            false,
        )
        .unwrap();
    lab.store
        .connection
        .lock()
        .unwrap()
        .execute(
            "UPDATE cg2_evolution_jobs SET attempt=?2,due=0 WHERE id=?1",
            params![lease.id, MAX_ATTEMPTS],
        )
        .unwrap();
    let next = lab
        .store
        .claim_evolution(&project, 0, false, 1)
        .unwrap()
        .unwrap();
    assert_ne!(next.event.object, lease.event.object);
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_evolution_jobs WHERE state='failed'"),
        1
    );
}

#[test]
fn changed_extractor_republishes_before_reusing_complete_claims() {
    let lab = Lab::new();
    let project = create(&lab, 0);
    let object = lab.object(
        &project,
        "idea",
        "Existing projection",
        "A grounded observation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    let input = lab.store.graph_claim_source(&project, &object).unwrap();
    lab.store
        .save_graph_claims(
            &input,
            "previous-extractor",
            extraction(input.snapshot(), ExtractionStatus::Complete),
        )
        .unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let pipeline = Pipeline {
        notices: None,
        extractor: Some(&Extractor),
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &fixture_policy(),
        retrieval: &Default::default(),
        cloud_index: None,
        stage: None,
    };
    assert!(step(&lab, &project, 0, &pipeline).is_some());
    assert_eq!(
        lab.store
            .current_graph_claims(&project, &object)
            .unwrap()
            .unwrap()
            .extractor,
        Extractor.version()
    );
    assert_eq!(one.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn review_only_progress_distinguishes_suggestions_from_incomplete_coverage() {
    let lab = Lab::new();
    let project = lab
        .store
        .stage_graph_project("Review-only progress", &identity(2))
        .unwrap()
        .id;
    add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    let config = lab.store.graph_embedding(&project).unwrap().unwrap();
    lab.store
        .set_graph_embedding_state(
            &project,
            &config,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    lab.store.enroll_evolution(&project).unwrap();
    lab.store.grant_app_graph(&project, "openai", true).unwrap();
    use crate::providers::{
        ai::AiService, ai_config::AiConfigStore, graph_app::Providers,
        secrets::tests::MemorySecretStore,
    };
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        std::sync::Arc::new(MemorySecretStore::default()),
        None,
    );
    let configured = Providers::new(
        &ai,
        &std::sync::Arc::new(crate::graph_v2::app_usage::StepUsage::new(120_000, 128)),
        "openai",
    )
    .unwrap();
    let one = Semantic {
        descriptor: configured.one.descriptor().clone(),
        ..Semantic::new("one", false)
    };
    let two = Semantic {
        descriptor: configured.two.descriptor().clone(),
        ..Semantic::new("two", true)
    };
    let judge = PlaygroundJudge {
        descriptor: configured.verifier.descriptor().clone(),
        inner: Judge::new(Reason::Grounded),
    };
    let mut policy = fixture_policy();
    policy.version = crate::graph_v2::classification::APP_DIAGNOSTIC_ROUTING.into();
    policy.max_cost_microusd = 100_000;
    let pipeline = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&judge),
        embedding: Some(&Embed(identity(2))),
        semantic: &policy,
        retrieval: &Default::default(),
        stage: None,
        cloud_index: Some(IndexBudget {
            max_objects: 1,
            max_requests: 2,
            max_input_tokens: 24_576,
            max_cost_microusd: Some(10_000),
            rate: Some(20_000),
        }),
    };
    for _ in 0..20 {
        let Some(due) = lab.store.app_graph_next_work(&project).unwrap() else {
            break;
        };
        step(&lab, &project, due, &pipeline).unwrap();
    }
    let progress = lab.store.evolution_progress(&project).unwrap();
    assert_eq!(progress.dirty_sources, 0);
    assert_eq!(progress.incomplete_sources, 2);
    assert_eq!(progress.review_only_sources, 2, "{progress:?}");
    assert!(progress.recent.iter().all(|job| job.state == "partial"));
    // A changed source must leave the review-only count immediately, without
    // classifying queued work as completed based on a historical job.
    revise(
        &lab,
        &project,
        &lab.store.list_knowledge_objects_in(Some(&project)).unwrap()[0].id,
        "App allows optional online sync.",
    );
    let changed = lab.store.evolution_progress(&project).unwrap();
    assert_eq!(changed.dirty_sources, 1);
    assert_eq!(changed.review_only_sources, 1);
}

#[test]
fn luna_citation_upgrade_preserves_valid_projections_and_unknown_attempts() {
    use crate::providers::graph_app::{Providers, LEGACY_LUNA_EXTRACTOR};
    struct Legacy;
    impl ClaimExtractor for Legacy {
        fn version(&self) -> &str {
            LEGACY_LUNA_EXTRACTOR
        }
        fn extract<'a>(
            &'a self,
            snapshot: &'a Snapshot,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>>
        {
            Box::pin(async move {
                match snapshot.title.as_str() {
                    "Complete" => Ok(extraction(snapshot, ExtractionStatus::Complete)),
                    "Rejected" => Err(ExtractionFailure::Provider(Failure::InvalidCitation)),
                    "Unknown" => Err(ExtractionFailure::Provider(Failure::UnknownAttempt)),
                    _ => Err(ExtractionFailure::Provider(Failure::Truncated)),
                }
            })
        }
    }
    let lab = Lab::new();
    let project = create(&lab, 0);
    let rejected = lab.object(
        &project,
        "idea",
        "Rejected",
        "A condition outside its anchor.",
    );
    let complete = lab.object(&project, "idea", "Complete", "A grounded observation.");
    lab.object(&project, "idea", "Unknown", "An interrupted extraction.");
    lab.object(&project, "idea", "Truncated", "A truncated extraction.");
    lab.store.enroll_evolution(&project).unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let pipeline = Pipeline {
        notices: None,
        extractor: Some(&Legacy),
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &fixture_policy(),
        retrieval: &Default::default(),
        cloud_index: None,
        stage: None,
    };
    for _ in 0..40 {
        let Some(due) = lab.store.app_graph_next_work(&project).unwrap() else {
            break;
        };
        step(&lab, &project, due, &pipeline).unwrap();
    }
    assert_eq!(lab.store.app_graph_next_work(&project).unwrap(), None);
    let before = lab
        .store
        .current_graph_claims(&project, &complete)
        .unwrap()
        .unwrap();
    use crate::providers::{
        ai::AiService, ai_config::AiConfigStore, secrets::tests::MemorySecretStore,
    };
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        std::sync::Arc::new(MemorySecretStore::default()),
        None,
    );
    let providers = Providers::new(
        &ai,
        &std::sync::Arc::new(crate::graph_v2::app_usage::StepUsage::new(120_000, 128)),
        "openai",
    )
    .unwrap();
    // No key/network: retaining the validated result must return before dispatch.
    let retained = run(lab
        .store
        .project_graph_claims(&project, &complete, &providers.extractor))
    .unwrap();
    assert_eq!(retained.fingerprint, before.fingerprint);
    assert_eq!(retained.extractor, LEGACY_LUNA_EXTRACTOR);
    assert_eq!(
        lab.store.luna_citation_recovery_sources(&project).unwrap(),
        BTreeSet::from([rejected])
    );
    let attempts = lab
        .store
        .query_i64_for_test("SELECT count(*) FROM cg2_evolution_attempts");
    lab.store.resume_luna_citations(&project).unwrap();
    lab.store.resume_luna_citations(&project).unwrap();
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        1
    );
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_evolution_attempts"),
        attempts
    );
}

#[test]
fn p4_wire_upgrade_reuses_classification_and_never_reopens_unknown_attempts() {
    p4_wire_upgrade_case(
        "openai",
        Failure::Budget,
        crate::providers::graph_app::LEGACY_LUNA_VERIFIER,
    );
    p4_wire_upgrade_case(
        "opencode",
        Failure::InvalidSchema,
        crate::providers::graph_app::PREVIOUS_MUSE_VERIFIER,
    );
}
fn p4_wire_upgrade_case(provider: &str, failure: Failure, old_version: &str) {
    use crate::providers::{
        ai::AiService, ai_config::AiConfigStore, graph_app::Providers,
        secrets::tests::MemorySecretStore,
    };
    struct BudgetVerifier(crate::graph_v2::classification::Descriptor, Failure);
    impl Verifier for BudgetVerifier {
        fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
            &self.0
        }
        fn qualified_for(&self, policy: &str) -> bool {
            matches!(
                policy,
                crate::graph_v2::verification::LUNA_DIAGNOSTIC_POLICY
                    | crate::graph_v2::verification::MUSE_DIAGNOSTIC_POLICY
            )
        }
        fn assess<'a>(
            &'a self,
            _: &'a crate::graph_v2::verification::Request,
        ) -> crate::graph_v2::verification::VerificationFuture<'a> {
            Box::pin(async move {
                Err(ProviderFailure {
                    reason: self.1,
                    input_tokens: None,
                    output_tokens: None,
                })
            })
        }
    }
    let lab = Lab::new();
    let project = lab
        .store
        .stage_graph_project("P4 upgrade", &identity(2))
        .unwrap()
        .id;
    let config = lab.store.graph_embedding(&project).unwrap().unwrap();
    lab.store
        .set_graph_embedding_state(
            &project,
            &config,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    add(&lab, &project, "A", "App requires permanent internet.");
    add(
        &lab,
        &project,
        "B",
        "App requires complete offline operation.",
    );
    lab.store.enroll_evolution(&project).unwrap();
    lab.store.grant_app_graph(&project, provider, true).unwrap();
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        std::sync::Arc::new(MemorySecretStore::default()),
        None,
    );
    let configured = Providers::new(
        &ai,
        &std::sync::Arc::new(crate::graph_v2::app_usage::StepUsage::new(120_000, 128)),
        provider,
    )
    .unwrap();
    let one = Semantic {
        descriptor: configured.one.descriptor().clone(),
        ..Semantic::new("one", false)
    };
    let two = Semantic {
        descriptor: configured.two.descriptor().clone(),
        ..Semantic::new("two", true)
    };
    let mut old = configured.verifier.descriptor().clone();
    old.capability_version = old_version.into();
    let old = BudgetVerifier(old, failure);
    let fixed = PlaygroundJudge {
        descriptor: configured.verifier.descriptor().clone(),
        inner: Judge::new(Reason::Grounded),
    };
    let mut policy = fixture_policy();
    policy.version = if provider == "opencode" {
        crate::graph_v2::classification::MUSE_DIAGNOSTIC_ROUTING
    } else {
        crate::graph_v2::classification::APP_DIAGNOSTIC_ROUTING
    }
    .into();
    policy.max_cost_microusd = 100_000;
    let mut pipeline = Pipeline {
        notices: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: Some(&old),
        embedding: Some(&Embed(identity(2))),
        semantic: &policy,
        retrieval: &Default::default(),
        stage: None,
        cloud_index: Some(IndexBudget {
            max_objects: 1,
            max_requests: 2,
            max_input_tokens: 24_576,
            max_cost_microusd: Some(10_000),
            rate: Some(20_000),
        }),
    };
    for _ in 0..20 {
        let Some(due) = lab.store.app_graph_next_work(&project).unwrap() else {
            break;
        };
        step(&lab, &project, due, &pipeline).unwrap();
    }
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    assert_eq!(
        p4_wire_sources(&lab.store.connection.lock().unwrap(), &project)
            .unwrap()
            .len(),
        2
    );
    let classifier_calls = one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst);
    // An uncertain reservation blocks recovery even when the edge still says budget.
    lab.store
        .connection
        .lock()
        .unwrap()
        .execute("UPDATE cg2_verification_attempts SET state='uncertain'", [])
        .unwrap();
    lab.store.resume_p4_wire_failures(&project).unwrap();
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    lab.store
        .connection
        .lock()
        .unwrap()
        .execute("UPDATE cg2_verification_attempts SET state='finished'", [])
        .unwrap();
    let attempts = lab
        .store
        .query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts");
    lab.store.resume_p4_wire_failures(&project).unwrap();
    lab.store.resume_p4_wire_failures(&project).unwrap();
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        2
    );
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts"),
        attempts
    );
    pipeline.verifier = Some(&fixed);
    for _ in 0..20 {
        let Some(due) = lab.store.app_graph_next_work(&project).unwrap() else {
            break;
        };
        step(&lab, &project, due, &pipeline).unwrap();
    }
    assert_eq!(
        one.calls.load(Ordering::SeqCst) + two.calls.load(Ordering::SeqCst),
        classifier_calls
    );
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .review_only_sources,
        2
    );
    assert!(
        p4_wire_sources(&lab.store.connection.lock().unwrap(), &project)
            .unwrap()
            .is_empty()
    );
    assert_eq!(lab.store.query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts WHERE json_extract(accounting,'$.failure') IN ('budget','invalid_schema')"), attempts);
}

#[test]
fn graph_discovery_delta_recovers_the_forty_source_late_projection_and_vector_frontier() {
    let lab = Lab::new();
    let project =
        super::super::arthurlabs_playground::prepare(&lab.store, "Late projection regression");
    let config = lab.store.graph_embedding(&project).unwrap().unwrap();
    lab.store
        .set_graph_embedding_state(
            &project,
            &config,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    lab.store.enroll_evolution(&project).unwrap();
    let objects = lab.store.list_knowledge_objects_in(Some(&project)).unwrap();
    let recovered = objects
        .iter()
        .find(|o| o.title == "Restart during provider response")
        .unwrap()
        .id
        .clone();
    // Store the actual111 audited projections, rebinding only project/object/revision
    // identities through native publication. No expected relation labels are used.
    let corpus: Vec<serde_json::Value> = serde_json::from_slice(include_bytes!(
        "../../../../../docs/architecture/cognitive-graph-v2/semantic-audit-2026-11-23/corpus.json"
    ))
    .unwrap();
    for object in &objects {
        let input = lab.store.graph_claim_source(&project, &object.id).unwrap();
        let mut e: Extraction = serde_json::from_value(
            corpus
                .iter()
                .find(|r| r["source"]["title"] == object.title)
                .unwrap()["payload"]
                .clone(),
        )
        .unwrap();
        e.key = input.snapshot().key.clone();
        if object.id == recovered {
            e.status = ExtractionStatus::Failed;
            e.claims.clear();
        }
        lab.store
            .save_graph_claims(&input, "late-fixture", e)
            .unwrap();
    }
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let mut semantic = fixture_policy();
    semantic.max_requests = 1;
    let budget = retrieval::Policy::default();
    let embed = PlaygroundEmbed(config.identity);
    let pipeline = Pipeline {
        notices: None,
        stage: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: None,
        embedding: Some(&embed),
        semantic: &semantic,
        retrieval: &budget,
        cloud_index: None,
    };
    let index_budget = IndexBudget {
        max_objects: 1,
        max_requests: 2,
        max_input_tokens: 100000,
        max_cost_microusd: None,
        rate: None,
    };
    for object in objects.iter().filter(|o| o.id != recovered) {
        run(lab.store.reconcile_graph_object(
            &project,
            &object.id,
            &embed,
            &index_budget,
            &AtomicBool::new(false),
        ))
        .unwrap();
    }
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_embeddings WHERE vector IS NOT NULL"),
        147
    );
    for _ in 0..600 {
        let due = lab.store.app_graph_next_work(&project).unwrap();
        if due.is_none() {
            break;
        }
        step(&lab, &project, due.unwrap(), &pipeline);
    }
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    let frozen: Vec<(String, String)> = {
        let c = lab.store.connection.lock().unwrap();
        let mut q = c
            .prepare(
                "SELECT id,plan FROM cg2_evolution_jobs WHERE project_id=?1 AND plan IS NOT NULL",
            )
            .unwrap();
        q.query_map([&project], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert!(frozen.len() >= 39);
    let before: Vec<String> = {
        let c = lab.store.connection.lock().unwrap();
        let mut q = c
            .prepare("SELECT id FROM cg2_semantic_requests ORDER BY id")
            .unwrap();
        q.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let input = lab.store.graph_claim_source(&project, &recovered).unwrap();
    let mut e: Extraction = serde_json::from_value(
        corpus
            .iter()
            .find(|r| r["source"]["title"] == "Restart during provider response")
            .unwrap()["payload"]
            .clone(),
    )
    .unwrap();
    e.key = input.snapshot().key.clone();
    lab.store
        .save_graph_claims(&input, "late-fixture", e)
        .unwrap();
    run(lab.store.reconcile_graph_object(
        &project,
        &recovered,
        &embed,
        &index_budget,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_embeddings WHERE vector IS NOT NULL"),
        151
    );
    for _ in 0..600 {
        let due = lab.store.app_graph_next_work(&project).unwrap();
        if due.is_none() {
            break;
        }
        step(&lab, &project, due.unwrap(), &pipeline);
    }
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
    let c = lab.store.connection.lock().unwrap();
    for (id, plan) in frozen {
        assert_eq!(
            c.query_row(
                "SELECT plan FROM cg2_evolution_jobs WHERE id=?1",
                [id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            plan
        );
    }
    for id in before {
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM cg2_semantic_requests WHERE id=?1",
                [id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
    let deltas: i64 = c
        .query_row(
            "SELECT count(*) FROM cg2_discovery_deltas WHERE project_id=?1",
            [&project],
            |r| r.get(0),
        )
        .unwrap();
    assert!(deltas >= 39);
    let recovered_observed:i64=c.query_row("SELECT count(*) FROM cg2_semantic_observations WHERE json_extract(payload,'$.input.a.snapshot.key.object')=?1 OR json_extract(payload,'$.input.b.snapshot.key.object')=?1",[&recovered],|r|r.get(0)).unwrap();
    assert!(recovered_observed > 0);
    drop(c);
    // Identical embedding publication must not produce a new discovery delta.
    run(lab.store.reconcile_graph_object(
        &project,
        &recovered,
        &embed,
        &IndexBudget {
            max_objects: 1,
            max_requests: 2,
            max_input_tokens: 100000,
            max_cost_microusd: None,
            rate: None,
        },
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
}

#[test]
fn graph_freshness_schema18_is_additive_atomic_and_delta_provenance_is_immutable() {
    use crate::storage::migrations::*;
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", true).unwrap();
    migrate_with(&mut c, &STEPS[..17]).unwrap();
    assert!(
        migrate_with_fault_for_test(&mut c, &STEPS, 18, MigrationFaultPoint::AfterVersionBump)
            .is_err()
    );
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        17
    );
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='cg2_discovery_deltas'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    migrate_with(&mut c, &STEPS[..18]).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        18
    );
    c.execute("INSERT INTO cg2_discovery_deltas VALUES('00000000-0000-4000-8000-000000000001','historical-object',?1,2,'cg2.discovery.2')",["a".repeat(64)]).unwrap();
    assert!(c
        .execute("UPDATE cg2_discovery_deltas SET source_generation=3", [])
        .is_err());
    assert!(c.execute("DELETE FROM cg2_discovery_deltas", []).is_err());
}

#[test]
fn schema19_moves_lease_exclusivity_from_project_to_source_atomically() {
    use crate::storage::migrations::*;
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", false).unwrap();
    migrate_with(&mut c, &STEPS[..18]).unwrap();
    assert!(
        migrate_with_fault_for_test(&mut c, &STEPS, 19, MigrationFaultPoint::AfterVersionBump)
            .is_err()
    );
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        18
    );
    let exists = |c: &Connection, name: &str| {
        c.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name=?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(
        exists(&c, "cg2_evolution_owner"),
        1,
        "a failed migration keeps project exclusivity"
    );
    let job = |c: &Connection, id: &str, object: &str| {
        c.execute("INSERT INTO cg2_evolution_jobs(id,project_id,object_id,source_generation,project_generation,state,attempt,snapshot)
        VALUES(?1,'p',?2,1,1,'running',1,'{}')",params![id,object])
    };
    job(&c, "a", "o1").unwrap();
    assert!(
        job(&c, "b", "o2").is_err(),
        "schema 18: one running job per project"
    );
    migrate_with(&mut c, &STEPS[..19]).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        19
    );
    assert_eq!(exists(&c, "cg2_evolution_owner"), 0);
    job(&c, "b", "o2").unwrap();
    assert!(
        job(&c, "c", "o1").is_err(),
        "schema 19: never two running jobs for one source"
    );
    assert_eq!(
        c.query_row("SELECT count(*) FROM cg2_evolution_jobs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn graph_late_vector_frontier_does_not_repeat_successful_pair_requests() {
    let lab = Lab::new();
    let project = lab
        .store
        .stage_graph_project("Late vectors", &identity(2))
        .unwrap()
        .id;
    let config = lab.store.graph_embedding(&project).unwrap().unwrap();
    lab.store
        .set_graph_embedding_state(
            &project,
            &config,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    lab.store.enroll_evolution(&project).unwrap();
    let a = add(&lab, &project, "Survey A", "Shared survey rule alpha.");
    let b = add(&lab, &project, "Survey B", "Shared survey rule beta.");
    let embed = Embed(config.identity);
    let index = IndexBudget {
        max_objects: 1,
        max_requests: 2,
        max_input_tokens: 100000,
        max_cost_microusd: None,
        rate: None,
    };
    run(lab
        .store
        .reconcile_graph_object(&project, &a, &embed, &index, &AtomicBool::new(false)))
    .unwrap();
    let one = Semantic::new("one", false);
    let two = Semantic::new("two", true);
    let semantic = fixture_policy();
    let retrieval = Default::default();
    let pipeline = Pipeline {
        notices: None,
        stage: None,
        extractor: None,
        one: &one,
        two: &two,
        verifier: None,
        embedding: None,
        semantic: &semantic,
        retrieval: &retrieval,
        cloud_index: None,
    };
    for _ in 0..30 {
        match lab.store.app_graph_next_work(&project).unwrap() {
            Some(due) => {
                step(&lab, &project, due, &pipeline);
            }
            None => break,
        }
    }
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    let calls = (
        one.calls.load(Ordering::SeqCst),
        two.calls.load(Ordering::SeqCst),
    );
    assert!(calls.0 > 0 && calls.1 > 0);
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
    run(lab
        .store
        .reconcile_graph_object(&project, &b, &embed, &index, &AtomicBool::new(false)))
    .unwrap();
    assert!(lab.store.evolution_progress(&project).unwrap().can_resume);
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 2);
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
    for _ in 0..30 {
        match lab.store.app_graph_next_work(&project).unwrap() {
            Some(due) => {
                step(&lab, &project, due, &pipeline);
            }
            None => break,
        }
    }
    assert_eq!(
        lab.store
            .evolution_progress(&project)
            .unwrap()
            .dirty_sources,
        0
    );
    assert_eq!(
        (
            one.calls.load(Ordering::SeqCst),
            two.calls.load(Ordering::SeqCst)
        ),
        calls
    );
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
    run(lab
        .store
        .reconcile_graph_object(&project, &b, &embed, &index, &AtomicBool::new(false)))
    .unwrap();
    assert_eq!(lab.store.refresh_discovery_deltas(&project).unwrap(), 0);
}

#[test]
#[ignore = "Read-only inference preflight on a disposable database copy; no providers are constructed"]
fn graph_native_incremental_live_preflight() {
    let path = std::path::PathBuf::from(
        std::env::var("ARTHUR_INCREMENTAL_PREFLIGHT_DB").expect("isolated DB required"),
    );
    assert!(path.starts_with("/tmp") || path.starts_with("/private/tmp"));
    let output =
        std::path::PathBuf::from(std::env::var("ARTHUR_INCREMENTAL_PREFLIGHT_OUTPUT").unwrap());
    let store = CaptureStore::open(&path).unwrap();
    let project = "6e434e5e-8c40-4d3b-90f3-7661ee12f677";
    let queued = store.refresh_discovery_deltas(project).unwrap();
    let mut base = std::collections::BTreeSet::new();
    let mut selected = std::collections::BTreeSet::new();
    let mut fresh = std::collections::BTreeSet::new();
    let mut groups = Vec::new();
    for _ in 0..40 {
        let Some(lease) = store
            .claim_evolution(project, 2_000_000_000, false, 1)
            .unwrap()
        else {
            break;
        };
        let mut diagnostic = Diagnostic::default();
        let (impacts, _) = store.invalidate_impacts(&lease, &mut diagnostic).unwrap();
        let mut discovery = store
            .discover_graph_candidates(
                project,
                &lease.event.object,
                &Default::default(),
                &AtomicBool::new(false),
            )
            .unwrap();
        for candidate in &discovery.candidates {
            if let (Some(a), Some(b)) = (&candidate.pair.focus.claim, &candidate.pair.other.claim) {
                let mut k = [a.clone(), b.clone()];
                k.sort();
                base.insert(k);
            }
        }
        store
            .add_impact_candidates(&lease, &mut discovery, &impacts)
            .unwrap();
        let inputs = store
            .classification_inputs(
                &discovery,
                crate::graph_v2::classification::MUSE_DIAGNOSTIC_ROUTING,
            )
            .unwrap();
        let c = store.connection.lock().unwrap();
        let mut local_fresh = Vec::new();
        let mut reused = 0;
        for input in inputs {
            let mut key = [input.pair.a.0.clone(), input.pair.b.0.clone()];
            key.sort();
            selected.insert(key.clone());
            let exists: bool = c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM cg2_evolution_pairs WHERE id=?1)",
                    [pair_key(&input)],
                    |r| r.get(0),
                )
                .unwrap();
            if exists {
                reused += 1;
            } else {
                fresh.insert(key.clone());
                local_fresh.push(key);
            }
        }
        drop(c);
        groups.push(serde_json::json!({"object":lease.event.object,"new_nomination_instances":local_fresh,"existing_nomination_instances":reused}));
        store
            .finish_evolution(
                &lease,
                2_000_000_000,
                State::Completed,
                diagnostic,
                None,
                false,
            )
            .unwrap();
    }
    std::fs::write(output,serde_json::to_vec_pretty(&serde_json::json!({"project":project,"delta_sources":queued,"base_unique":base.len(),"with_native_incident_expansion_unique":selected.len(),"new_unique":fresh.len(),"new_claim_pairs":fresh,"groups":groups})).unwrap()).unwrap();
}

/// CGv2.5 Phase 0: provider-aware concurrency and streaming verification must
/// publish exactly the graph that the serial worker publishes.
#[test]
fn phase0_concurrent_streaming_worker_publishes_the_same_graph_as_serial() {
    use crate::graph_v2_concurrency::ProviderLimiter;
    let ideas = [
        (
            "Owner",
            "The control plane should assign one owner to each active workflow.",
        ),
        (
            "Отговорник",
            "Контролният слой определя само един отговорник за всеки активен процес.",
        ),
        ("Online", "App requires permanent internet."),
        ("Offline", "App requires complete offline operation."),
        ("Sync", "The editor offers optional online sync."),
        (
            "Encrypted sync",
            "The editor offers encrypted online sync for teams.",
        ),
        ("Plants", "Office plants are watered on Fridays."),
        ("Meeting", "The team meets on Tuesday mornings."),
    ];
    let mut graphs = Vec::new();
    for limiter in [
        ProviderLimiter::serial(),
        ProviderLimiter::new([("fixture", 3)], 1),
    ] {
        let lab = Lab::new();
        let project = create(&lab, 0);
        lab.store.enroll_evolution(&project).unwrap();
        let titles: BTreeMap<String, &str> = ideas
            .iter()
            .map(|(title, body)| (lab.object(&project, "idea", title, body), *title))
            .collect();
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
        let mut settled = false;
        for _ in 0..40 {
            let state = run(lab.store.step_evolution_with(
                &project,
                0,
                &pipeline,
                &AtomicBool::new(false),
                &crate::graph_v2_concurrency::Schedule::with_limiter(limiter.clone()),
            ))
            .unwrap();
            if state.is_none() {
                settled = true;
                break;
            }
        }
        assert!(settled, "job intake did not settle");
        let mut edges: Vec<String> = active(&lab, &project)
            .into_iter()
            .map(|edge| {
                let (a, b) = edge.endpoints();
                let mut ends = [titles[a], titles[b]];
                ends.sort();
                format!("{:?}|{:?}|{}|{}", edge.kind, edge.status, ends[0], ends[1])
            })
            .collect();
        edges.sort();
        edges.dedup();
        graphs.push((
            edges,
            one.calls.load(Ordering::SeqCst),
            two.calls.load(Ordering::SeqCst),
        ));
    }
    assert!(!graphs[0].0.is_empty(), "fixture should publish relations");
    assert_eq!(
        graphs[0].0, graphs[1].0,
        "concurrency changed the published graph"
    );
    assert_eq!(
        (graphs[0].1, graphs[0].2),
        (graphs[1].1, graphs[1].2),
        "concurrency changed request volume"
    );
}

// ---------------------------------------------------------------------------
// CGv2.5 Phase 0b: cross-source pipeline.
// ---------------------------------------------------------------------------
mod phase0b {
    use super::*;
    use crate::graph_v2::app_usage::StepUsage;
    use crate::graph_v2_concurrency::{join2, ProviderLimiter, Schedule};
    use crate::graph_v2_pipeline::{drive, Control, Report, Ticket};
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    const IDEAS: [(&str, &str); 12] = [
        (
            "Owner",
            "The control plane should assign one owner to each active workflow.",
        ),
        (
            "Отговорник",
            "Контролният слой определя само един отговорник за всеки активен процес.",
        ),
        ("Online", "App requires permanent internet."),
        ("Offline", "App requires complete offline operation."),
        ("Sync", "The editor offers optional online sync."),
        (
            "Encrypted sync",
            "The editor offers encrypted online sync for teams.",
        ),
        ("Plants", "Office plants are watered on Fridays."),
        ("Meeting", "The team meets on Tuesday mornings."),
        ("Lunch", "Lunch orders close at eleven."),
        ("Badges", "Visitors wear paper badges."),
        ("Printer", "The printer is on the second floor."),
        ("Parking", "Parking spots rotate monthly."),
    ];

    /// In-flight and call counters per provider key, plus an "all" total.
    #[derive(Default)]
    pub(super) struct Track {
        state: Mutex<BTreeMap<String, (usize, usize, usize)>>, // live, peak, calls
    }
    pub(super) struct Entered<'a>(&'a Track, &'static str);
    impl Track {
        fn enter(&self, key: &'static str) -> Entered<'_> {
            let mut state = self.state.lock().unwrap();
            for k in [key, "all"] {
                let entry = state.entry(k.into()).or_default();
                entry.0 += 1;
                entry.1 = entry.1.max(entry.0);
                entry.2 += 1;
            }
            Entered(self, key)
        }
        fn peak(&self, key: &str) -> usize {
            self.state.lock().unwrap().get(key).map_or(0, |e| e.1)
        }
        fn calls(&self, key: &str) -> usize {
            self.state.lock().unwrap().get(key).map_or(0, |e| e.2)
        }
    }
    impl Drop for Entered<'_> {
        fn drop(&mut self) {
            let mut state = self.0.state.lock().unwrap();
            for k in [self.1, "all"] {
                state.get_mut(k).unwrap().0 -= 1;
            }
        }
    }

    struct Slow<'a> {
        inner: &'a dyn Provider,
        key: &'static str,
        delay: u64,
        track: &'a Track,
        /// Metered like the app's Drex adapter, through the shared meter.
        meter: &'a StepUsage,
    }
    impl Provider for Slow<'_> {
        fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
            self.inner.descriptor()
        }
        fn classify<'a>(
            &'a self,
            request: &'a Request,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>>
        {
            Box::pin(async move {
                let _entered = self.track.enter(self.key);
                // Also count the provider family the shared limiter keys on.
                let _family = self.track.enter("fixture");
                let dispatch = self
                    .meter
                    .dispatch(10)
                    .expect("step meter admits the request");
                tokio::time::sleep(Duration::from_millis(self.delay)).await;
                let result = self.inner.classify(request).await;
                dispatch.report(7);
                result
            })
        }
    }

    struct SlowExtractor<'a> {
        track: &'a Track,
        delay: u64,
        fail_once: Mutex<BTreeSet<String>>,
        during: Option<&'a (dyn Fn(&str) + Send + Sync)>,
    }
    impl ClaimExtractor for SlowExtractor<'_> {
        fn version(&self) -> &str {
            "evolution-fixture"
        }
        fn extract<'a>(
            &'a self,
            snapshot: &'a Snapshot,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Extraction, ExtractionFailure>>
        {
            Box::pin(async move {
                let _entered = self.track.enter("p1");
                tokio::time::sleep(Duration::from_millis(self.delay)).await;
                if let Some(during) = self.during {
                    during(&snapshot.title);
                }
                if self.fail_once.lock().unwrap().remove(&snapshot.title) {
                    return Err(ExtractionFailure::MalformedOutput);
                }
                Ok(extraction(snapshot, ExtractionStatus::Complete))
            })
        }
    }

    struct SlowEmbed<'a> {
        identity: EmbeddingIdentity,
        track: &'a Track,
        delay: u64,
        /// Texts containing this marker are indexed much later.
        late: Option<(&'static str, u64)>,
        /// Content-dependent bag-of-words vectors instead of one shared vector.
        bag: bool,
    }
    /// Hashed bag of content tokens, normalized: similar wording, similar vector.
    fn bag_vector(text: &str, dims: usize) -> Vec<f32> {
        let mut v = vec![0f32; dims];
        for token in crate::storage::graph_v2_index::content_tokens(text) {
            let h = crate::graph_v2::embedding::digest(token.as_bytes());
            let slot = usize::from_str_radix(&h[..8], 16).unwrap() % dims;
            v[slot] += 1.0;
        }
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        v.iter_mut().for_each(|x| *x /= norm);
        if v.iter().all(|x| *x == 0.0) {
            v[0] = 1.0;
        }
        v
    }
    impl embedding::Provider for SlowEmbed<'_> {
        fn identity(&self) -> &EmbeddingIdentity {
            &self.identity
        }
        fn embed<'a>(
            &'a self,
            texts: &'a [String],
        ) -> crate::async_util::BoxFuture<
            'a,
            std::result::Result<embedding::Batch, embedding::Failure>,
        > {
            Box::pin(async move {
                let _entered = self.track.enter("embed");
                for _ in texts {
                    drop(self.track.enter("embed_text"));
                }
                let extra = self
                    .late
                    .filter(|(marker, _)| texts.iter().any(|t| t.contains(marker)))
                    .map_or(0, |(_, ms)| ms);
                tokio::time::sleep(Duration::from_millis(self.delay + extra)).await;
                let mut vector = vec![0.0; self.identity.dimensions as usize];
                vector[0] = 1.0;
                let dims = self.identity.dimensions as usize;
                let inputs = if self.bag {
                    texts.iter().map(|t| Some(bag_vector(t, dims))).collect()
                } else {
                    vec![Some(vector); texts.len()]
                };
                Ok(embedding::Batch {
                    provider: self.identity.provider.clone(),
                    model: self.identity.model.clone(),
                    model_revision: self.identity.revision.clone(),
                    inputs,
                    input_tokens: Some(10),
                })
            })
        }
    }

    pub(super) struct Outcome {
        graph: Vec<String>,
        report: Report,
        tickets: Vec<(u64, u64)>,
        first_relation: Option<(Duration, i64)>,
        elapsed: Duration,
    }

    fn graph(lab: &Lab, project: &str, titles: &BTreeMap<String, &str>) -> Vec<String> {
        let mut edges: Vec<String> = active(lab, project)
            .into_iter()
            .map(|edge| {
                // Semantic orientation (source -> target), independent of which
                // side happened to nominate the pair.
                let (a, b) = edge.endpoints();
                let mut ends = [titles[a], titles[b]];
                if edge.direction == Direction::Symmetric {
                    ends.sort();
                }
                format!("{:?}|{:?}|{}->{}", edge.kind, edge.status, ends[0], ends[1])
            })
            .collect();
        edges.sort();
        edges.dedup();
        edges
    }

    /// Every unordered claim pair is classified by S1 at most once, and every
    /// verified candidate has at most one verification attempt.
    fn assert_no_duplicate_dispatch(lab: &Lab) {
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM (SELECT min(json_extract(payload,'$.input.pair.a'),json_extract(payload,'$.input.pair.b')) lo,
                   max(json_extract(payload,'$.input.pair.a'),json_extract(payload,'$.input.pair.b')) hi
                 FROM cg2_semantic_observations WHERE json_extract(payload,'$.one') IS NOT NULL
                 GROUP BY lo,hi HAVING count(*)>1)"
            ),
            0,
            "an unordered claim pair was classified twice"
        );
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM (SELECT candidate_id FROM cg2_verification_attempts GROUP BY run_id,candidate_id HAVING count(*)>1)"
            ),
            0,
            "a candidate was verified twice"
        );
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM (SELECT a.candidate_id FROM cg2_semantic_attempts a GROUP BY a.run_id,a.candidate_id,a.stage HAVING count(*)>1)"
            ),
            0
        );
    }

    /// Job-state and reason counts, for diagnosing waits and churn.
    fn job_metrics(lab: &Lab) -> serde_json::Value {
        let c = lab.store.connection.lock().unwrap();
        let mut states = BTreeMap::new();
        let mut q = c
            .prepare("SELECT state,count(*),sum(attempt) FROM cg2_evolution_jobs GROUP BY state")
            .unwrap();
        for row in q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .unwrap()
        {
            let (state, n, attempts) = row.unwrap();
            states.insert(state, serde_json::json!({"jobs": n, "attempts": attempts}));
        }
        let mut reasons = BTreeMap::<String, i64>::new();
        let mut q = c
            .prepare("SELECT diagnostic FROM cg2_evolution_attempts WHERE diagnostic IS NOT NULL")
            .unwrap();
        for row in q.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            let d: serde_json::Value = serde_json::from_str(&row.unwrap()).unwrap();
            for reason in d["reasons"].as_array().into_iter().flatten() {
                *reasons
                    .entry(reason.as_str().unwrap_or_default().into())
                    .or_default() += 1;
            }
        }
        let attempts: i64 = c
            .query_row("SELECT count(*) FROM cg2_evolution_attempts", [], |r| {
                r.get(0)
            })
            .unwrap();
        serde_json::json!({"states": states, "attempt_rows": attempts, "reasons": reasons})
    }

    pub(super) struct Rig<'a> {
        lab: Lab,
        project: String,
        titles: BTreeMap<String, &'static str>,
        track: &'a Track,
    }

    pub(super) fn rig<'a>(track: &'a Track, ideas: &[(&'static str, &'static str)]) -> Rig<'a> {
        let lab = Lab::new();
        let project = create(&lab, 0);
        lab.store.enroll_evolution(&project).unwrap();
        let titles = ideas
            .iter()
            .map(|(title, body)| (lab.object(&project, "idea", title, body), *title))
            .collect();
        Rig {
            lab,
            project,
            titles,
            track,
        }
    }

    pub(super) fn rig_cloud<'a>(
        track: &'a Track,
        ideas: &[(&'static str, &'static str)],
    ) -> Rig<'a> {
        let lab = Lab::new();
        let project = lab
            .store
            .create_graph_project("Evolution cloud", &identity(2), true)
            .unwrap()
            .id;
        lab.store.enroll_evolution(&project).unwrap();
        let titles = ideas
            .iter()
            .map(|(title, body)| (lab.object(&project, "idea", title, body), *title))
            .collect();
        Rig {
            lab,
            project,
            titles,
            track,
        }
    }

    struct Knobs<'a> {
        /// Cloud embeddings with the application's per-object index budget (the real app path).
        cloud: bool,
        fail_once: &'a [&'a str],
        late: Option<(&'static str, u64)>,
        extract_during: Option<&'a (dyn Fn(&str) + Send + Sync)>,
        stop_after: Option<Duration>,
        abandon_after: Option<Duration>,
        bag_embed: bool,
        /// CGv2.5 Phase 1b: native segmentation instead of the P1 fixture.
        native: bool,
        /// Drex fixture returns the semantic fixture label instead of no_relation.
        drex_labels: bool,
    }
    impl Default for Knobs<'_> {
        fn default() -> Self {
            Self {
                cloud: false,
                fail_once: &[],
                late: None,
                extract_during: None,
                stop_after: None,
                abandon_after: None,
                bag_embed: false,
                native: false,
                drex_labels: false,
            }
        }
    }

    fn execute(rig: &Rig<'_>, schedule: &Schedule, knobs: Knobs<'_>) -> Option<Outcome> {
        let shared = StepUsage::new(1_000_000, 100_000);
        let one_inner = Semantic::new("one", knobs.drex_labels);
        let two_inner = Semantic::new("two", true);
        let one = Slow {
            inner: &one_inner,
            key: "s1",
            delay: 15,
            track: rig.track,
            meter: &shared,
        };
        let two = Slow {
            inner: &two_inner,
            key: "s2",
            delay: 25,
            track: rig.track,
            meter: &shared,
        };
        let extractor = SlowExtractor {
            track: rig.track,
            delay: 30,
            fail_once: Mutex::new(knobs.fail_once.iter().map(|t| t.to_string()).collect()),
            during: knobs.extract_during,
        };
        let embed = SlowEmbed {
            identity: identity(if knobs.cloud { 2 } else { 0 }),
            track: rig.track,
            delay: 10,
            late: knobs.late,
            bag: knobs.bag_embed,
        };
        let judge = Judge::new(Reason::Grounded);
        let policy = fixture_policy();
        let retrieval = Default::default();
        let segments = crate::graph_v2::segments::SegmentExtractor;
        let pipeline = Pipeline {
            notices: None,
            extractor: if knobs.native {
                Some(&segments as &dyn ClaimExtractor)
            } else {
                Some(&extractor)
            },
            one: &one,
            two: &two,
            verifier: Some(&judge),
            embedding: Some(&embed),
            semantic: &policy,
            retrieval: &retrieval,
            cloud_index: knobs.cloud.then_some(IndexBudget {
                max_objects: 1,
                max_requests: 2,
                max_input_tokens: 24_576,
                max_cost_microusd: Some(10_000),
                rate: Some(20_000),
            }),
            stage: None,
        };
        let stop = AtomicBool::new(false);
        let done = AtomicBool::new(false);
        let tickets = Mutex::new(Vec::new());
        let first_seen: Mutex<Option<(Duration, i64)>> = Mutex::new(None);
        // Logical clock: every reading advances 5 s, so retry backoff never
        // turns into real sleeping in tests. Ordering and dues are unchanged.
        let logical = std::sync::atomic::AtomicI64::new(1_900_000_000);
        let clock = || logical.fetch_add(5, Ordering::SeqCst);
        let lab = &rig.lab;
        let project = rig.project.as_str();
        let started = std::time::Instant::now();
        let driver = async {
            let report = drive(
                &lab.store,
                project,
                &pipeline,
                schedule,
                &stop,
                &clock,
                || lab.store.app_graph_next_work(project),
                || {
                    Ok(Ticket {
                        id: uuid::Uuid::new_v4().to_string(),
                        meter: Arc::new(StepUsage::new(1_000_000, 10_000)),
                    })
                },
                |ticket, result| {
                    result.as_ref().expect("pipelined step");
                    tickets.lock().unwrap().push(ticket.meter.take());
                    // Sampled at every step completion, not by a timer, so CPU
                    // load cannot make the measurement miss the first relation.
                    let mut first = first_seen.lock().unwrap();
                    if first.is_none() && !active(lab, project).is_empty() {
                        let running = lab.store.query_i64_for_test(
                            "SELECT count(*) FROM cg2_evolution_jobs WHERE state='running'",
                        ) + lab.store.query_i64_for_test(
                            "SELECT count(*) FROM cg2_evolution_sources WHERE generation>consumed",
                        );
                        *first = Some((started.elapsed(), running));
                    }
                    Control::Continue
                },
            )
            .await;
            done.store(true, Ordering::SeqCst);
            report
        };
        let watcher = async {
            while !done.load(Ordering::SeqCst) {
                if let Some(limit) = knobs.stop_after {
                    if started.elapsed() >= limit {
                        stop.store(true, Ordering::SeqCst);
                    }
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        };
        let joined = join2(driver, watcher);
        let (report, ()) = match knobs.abandon_after {
            // Simulated crash: the driver future is dropped mid-flight.
            Some(limit) => run(async move { tokio::time::timeout(limit, joined).await }).ok()?,
            None => run(joined),
        };
        assert_eq!(
            shared.take(),
            (0, 0),
            "all provider usage was attributed to step meters"
        );
        Some(Outcome {
            graph: graph(lab, project, &rig.titles),
            report,
            tickets: tickets.into_inner().unwrap(),
            first_relation: first_seen.into_inner().unwrap(),
            elapsed: started.elapsed(),
        })
    }

    fn limits() -> ProviderLimiter {
        ProviderLimiter::new([("fixture", 3), ("p1", 2), ("embed", 2)], 1)
    }
    fn pipelined() -> Schedule {
        Schedule::pipelined(limits(), 4, "p1", "embed")
    }
    fn serial() -> Schedule {
        let mut schedule = Schedule::with_limiter(ProviderLimiter::serial());
        schedule.extraction_provider = None;
        schedule
    }

    #[test]
    fn pipelined_scheduler_matches_serial_graph_without_duplicate_dispatch() {
        let serial_track = Track::default();
        let serial_rig = rig(&serial_track, &IDEAS);
        let serial_out = execute(&serial_rig, &serial(), Knobs::default()).unwrap();
        assert_eq!(serial_out.report.peak_running_steps, 1);
        assert!(!serial_out.graph.is_empty());

        let track = Track::default();
        let piped = rig(&track, &IDEAS);
        let out = execute(&piped, &pipelined(), Knobs::default()).unwrap();
        println!(
            "CG25_JOBS {}",
            serde_json::json!({
                "serial_ms": serial_out.elapsed.as_millis(), "pipelined_ms": out.elapsed.as_millis(),
                "serial": job_metrics(&serial_rig.lab), "pipelined": job_metrics(&piped.lab)
            })
        );
        assert_eq!(
            out.graph, serial_out.graph,
            "pipelining changed the published graph"
        );
        // Concurrent jobs really did nominate the same unordered pairs: later
        // plans recorded them as shared instead of classifying them again.
        let shared = piped.lab.store.query_i64_for_test(
            "SELECT coalesce(sum(json_array_length(plan,'$.shared')),0) FROM cg2_evolution_jobs WHERE plan IS NOT NULL",
        );
        assert!(shared > 0, "no pair contention was exercised");
        assert_no_duplicate_dispatch(&piped.lab);
        assert_no_duplicate_dispatch(&serial_rig.lab);

        // Concurrent extraction across independent sources, under the shared ceiling.
        assert!(track.peak("p1") >= 2, "P1 never overlapped");
        assert!(track.peak("p1") <= 2);
        assert!(track.peak("embed") <= 2);
        assert!(track.peak("fixture") <= 3, "shared S1/S2 ceiling exceeded");
        assert!(
            track.peak("fixture") >= 2,
            "S1/S2 never overlapped across sources"
        );
        assert!(out.report.peak_running_steps >= 2 && out.report.peak_running_steps <= 4);
        // Several providers work at once on different sources.
        assert!(
            track.peak("all") >= 3,
            "providers never overlapped across sources (peak {})",
            track.peak("all")
        );
        // Accounting equivalence: the same paid S1/S2 volume, all attributed per step.
        let metered: u64 = out.tickets.iter().map(|t| t.0).sum();
        let calls = (track.calls("s1") + track.calls("s2")) as u64;
        assert_eq!(
            metered,
            7 * calls,
            "per-step meters must account for every request"
        );
        assert!(
            out.tickets.iter().all(|t| t.1 == 0),
            "no unresolved usage after settled steps"
        );
        // Paid volume is reported, not equated: pair nomination order differs
        // between schedules. Duplicate dispatch is asserted separately.
        // Progressive publication: the first relation appears while work remains.
        let (at, remaining) = out.first_relation.expect("a relation was published");
        assert!(
            remaining > 0,
            "the first relation waited for the whole project"
        );
        assert!(at < out.elapsed);
        // Frontier convergence: quiescent, with no further deltas or work.
        assert_eq!(
            piped
                .lab
                .store
                .refresh_discovery_deltas(&piped.project)
                .unwrap(),
            0
        );
        assert_eq!(
            piped.lab.store.app_graph_next_work(&piped.project).unwrap(),
            None
        );
        println!(
            "CG25_PIPELINE {}",
            serde_json::json!({
                "serial_ms": serial_out.elapsed.as_millis(), "pipelined_ms": out.elapsed.as_millis(),
                "serial_first_relation_ms": serial_out.first_relation.map(|f| f.0.as_millis()),
                "pipelined_first_relation_ms": out.first_relation.map(|f| f.0.as_millis()),
                "serial_steps": serial_out.report.steps, "pipelined_steps": out.report.steps,
                "serial_backoff_wait_ms": serial_out.report.backoff_wait_ms, "pipelined_backoff_wait_ms": out.report.backoff_wait_ms,
                "serial_empty_claims": serial_out.report.empty_claims, "pipelined_empty_claims": out.report.empty_claims,
                "deltas_serial": serial_rig.lab.store.query_i64_for_test("SELECT count(*) FROM cg2_discovery_deltas"),
                "deltas_pipelined": piped.lab.store.query_i64_for_test("SELECT count(*) FROM cg2_discovery_deltas"),
                "peak": {"p1": track.peak("p1"), "embed": track.peak("embed"), "fixture": track.peak("fixture"), "all": track.peak("all")},
                "s1_calls": track.calls("s1"), "s2_calls": track.calls("s2"),
                "serial_s1_calls": serial_track.calls("s1"), "serial_s2_calls": serial_track.calls("s2")
            })
        );
    }

    /// Twenty sources, native segments, cloud embeddings and four concurrent jobs: every source must
    /// complete. Preparation yields (claims published, index prepared) are deliberate hand-offs and
    /// must not consume the retry budget that guards genuine partial or deferred outcomes.
    #[test]
    fn pipelined_native_cloud_run_completes_every_source() {
        let ideas: Vec<(&'static str, &'static str)> = (0..20)
            .map(|n| {
                (
                    &*Box::leak(format!("Source {n}").into_boxed_str()),
                    &*Box::leak(
                        format!("Distinct statement number {n} about topic {n}.").into_boxed_str(),
                    ),
                )
            })
            .collect();
        let track = Track::default();
        let rig = rig_cloud(&track, &ideas);
        let reasoner = Arc::new(FixtureReasoner::default());
        let out = execute(
            &rig,
            &reasoning(&reasoner),
            Knobs {
                cloud: true,
                ..native()
            },
        )
        .unwrap();
        let stuck = rig.lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_evolution_jobs WHERE state IN ('partial','deferred','failed','pending','running')",
        );
        let progress = rig.lab.store.evolution_progress(&rig.project).unwrap();
        assert_eq!(
            (stuck, progress.dirty_sources, progress.incomplete_sources),
            (0, 0, 0),
            "{:?}\n{}",
            out.report,
            job_metrics(&rig.lab)
        );
    }

    /// Cancelling a pipelined reasoner run with requests in flight and then resuming must never send a
    /// reasoner request twice and must leave no job running. Completing every source after a cancel is
    /// NOT asserted: durable pair ownership can leave waiting sources incomplete (known limitation,
    /// tracked in GitHub issue #9), and where the cancel lands depends on the platform's timing.
    #[test]
    fn pipelined_reasoner_run_cancelled_midway_resumes_without_repeating_dispatch() {
        let ideas: Vec<(&'static str, &'static str)> = (0..20)
            .map(|n| {
                (
                    &*Box::leak(format!("Source {n}").into_boxed_str()),
                    &*Box::leak(
                        format!("Distinct statement number {n} about topic {n}.").into_boxed_str(),
                    ),
                )
            })
            .collect();
        let track = Track::default();
        let rig = rig_cloud(&track, &ideas);
        let reasoner = Arc::new(FixtureReasoner::default());
        let cancelled = execute(
            &rig,
            &reasoning(&reasoner),
            Knobs {
                cloud: true,
                stop_after: Some(Duration::from_millis(900)),
                ..native()
            },
        )
        .unwrap();
        assert_eq!(
            cancelled.report.outcome, "cancelled",
            "{:?}",
            cancelled.report
        );
        rig.lab
            .store
            .resume_cancelled_evolution(&rig.project)
            .unwrap();
        execute(
            &rig,
            &reasoning(&reasoner),
            Knobs {
                cloud: true,
                ..native()
            },
        )
        .unwrap();
        no_repeated_reasoner_dispatch(&rig.lab, &reasoner);
        assert_eq!(
            rig.lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_evolution_jobs WHERE state='running'"
            ),
            0
        );
    }

    #[test]
    fn late_extraction_and_late_embedding_are_recovered_through_the_frontier() {
        let reference_track = Track::default();
        let reference = rig(&reference_track, &IDEAS);
        let expected = execute(&reference, &serial(), Knobs::default())
            .unwrap()
            .graph;

        let track = Track::default();
        let late = rig(&track, &IDEAS);
        let out = execute(
            &late,
            &pipelined(),
            Knobs {
                // "Offline" fails its first extraction; "Encrypted sync" is indexed last.
                fail_once: &["Offline"],
                late: Some(("encrypted online sync", 400)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            out.graph, expected,
            "late projections or vectors lost a relation"
        );
        assert_no_duplicate_dispatch(&late.lab);
        assert_eq!(
            late.lab
                .store
                .refresh_discovery_deltas(&late.project)
                .unwrap(),
            0,
            "frontier converged"
        );
        let deltas = late
            .lab
            .store
            .query_i64_for_test("SELECT count(*) FROM cg2_discovery_deltas");
        assert!(
            deltas as usize <= IDEAS.len(),
            "one delta wave at most ({deltas})"
        );
    }

    #[test]
    fn cancellation_and_crash_mid_pipeline_never_resend_and_resume_to_the_same_graph() {
        let reference_track = Track::default();
        let reference = rig(&reference_track, &IDEAS);
        let expected = execute(&reference, &serial(), Knobs::default())
            .unwrap()
            .graph;

        // Cancellation with requests in flight.
        let track = Track::default();
        let cancelled = rig(&track, &IDEAS);
        let out = execute(
            &cancelled,
            &pipelined(),
            Knobs {
                stop_after: Some(Duration::from_millis(120)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(out.report.outcome, "cancelled");
        assert_eq!(
            cancelled.lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_evolution_jobs WHERE state='running'"
            ),
            0
        );
        cancelled
            .lab
            .store
            .resume_cancelled_evolution(&cancelled.project)
            .unwrap();
        let resumed = execute(&cancelled, &pipelined(), Knobs::default()).unwrap();
        assert_no_duplicate_dispatch(&cancelled.lab);
        assert!(
            resumed.graph.iter().all(|edge| expected.contains(edge)),
            "resume published an unexpected relation"
        );

        // Crash: the driver is dropped with leases and requests outstanding.
        let crash_track = Track::default();
        let crashed = rig(&crash_track, &IDEAS);
        assert!(execute(
            &crashed,
            &pipelined(),
            Knobs {
                abandon_after: Some(Duration::from_millis(150)),
                ..Default::default()
            }
        )
        .is_none());
        let interrupted = crashed
            .lab
            .store
            .recover_evolution(&crashed.project)
            .unwrap();
        assert!(interrupted >= 1, "the crash left running leases");
        let recovered = execute(&crashed, &pipelined(), Knobs::default()).unwrap();
        assert_no_duplicate_dispatch(&crashed.lab);
        assert!(recovered.graph.iter().all(|edge| expected.contains(edge)));
    }

    #[test]
    fn a_source_edited_mid_pipeline_never_publishes_a_relation_from_its_old_revision() {
        let track = Track::default();
        let edited = rig(&track, &IDEAS);
        let online = edited
            .titles
            .iter()
            .find(|(_, t)| **t == "Online")
            .unwrap()
            .0
            .clone();
        let lab = &edited.lab;
        let fired = AtomicBool::new(false);
        let edit = |title: &str| {
            if title == "Plants" && !fired.swap(true, Ordering::SeqCst) {
                lab.store
                    .update_object(
                        &online,
                        Changes {
                            body: Some("App works with or without a network.".into()),
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
        };
        let out = execute(
            &edited,
            &pipelined(),
            Knobs {
                extract_during: Some(&edit),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(fired.load(Ordering::SeqCst));
        assert!(
            !out.graph.iter().any(|edge| edge.contains("Contradicts")),
            "a contradiction from the superseded revision was published: {:?}",
            out.graph
        );
        assert_no_duplicate_dispatch(lab);
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_evolution_jobs WHERE state='running'"
            ),
            0
        );
    }

    // -----------------------------------------------------------------------
    // CGv2.5 Phase 1a: scoped discovery and streaming classification.
    // -----------------------------------------------------------------------
    fn scoped(streaming: bool) -> Schedule {
        let mut schedule = pipelined();
        schedule.scoped_discovery = true;
        schedule.streaming = streaming;
        schedule
    }

    fn deltas(lab: &Lab) -> i64 {
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_discovery_deltas")
    }

    fn edit(rig: &Rig<'_>, title: &str, body: &str) {
        let id = rig
            .titles
            .iter()
            .find(|(_, t)| **t == title)
            .unwrap()
            .0
            .clone();
        rig.lab
            .store
            .update_object(
                &id,
                Changes {
                    body: Some(body.into()),
                    ..Default::default()
                },
            )
            .unwrap();
    }

    fn bag() -> Knobs<'static> {
        Knobs {
            bag_embed: true,
            ..Default::default()
        }
    }

    #[test]
    fn scoped_cold_start_publishes_the_same_graph_as_project_wide_discovery() {
        let legacy_track = Track::default();
        let legacy = rig(&legacy_track, &IDEAS);
        let expected = execute(&legacy, &pipelined(), bag()).unwrap();
        let track = Track::default();
        let scoped_rig = rig(&track, &IDEAS);
        let out = execute(&scoped_rig, &scoped(true), bag()).unwrap();
        assert_eq!(
            out.graph, expected.graph,
            "scoped discovery changed the cold-start graph"
        );
        assert_no_duplicate_dispatch(&scoped_rig.lab);
        assert!(
            deltas(&scoped_rig.lab) <= deltas(&legacy.lab),
            "scoped cold start did more rediscovery"
        );
        println!(
            "CG25_SCOPED_COLD legacy_deltas={} scoped_deltas={} legacy_s1={} scoped_s1={}",
            deltas(&legacy.lab),
            deltas(&scoped_rig.lab),
            legacy_track.calls("s1"),
            track.calls("s1")
        );
    }

    #[test]
    fn an_unrelated_edit_does_not_trigger_project_wide_rediscovery() {
        let mut measured = Vec::new();
        for schedule in [pipelined(), scoped(true)] {
            let track = Track::default();
            let r = rig(&track, &IDEAS);
            execute(&r, &schedule, bag()).unwrap();
            let before = (deltas(&r.lab), track.calls("s1"), track.calls("s2"));
            edit(&r, "Plants", "Office plants are watered on Mondays.");
            execute(&r, &schedule, bag()).unwrap();
            let after = (deltas(&r.lab), track.calls("s1"), track.calls("s2"));
            assert_no_duplicate_dispatch(&r.lab);
            measured.push((after.0 - before.0, after.1 - before.1, after.2 - before.2));
        }
        let (legacy, scoped) = (measured[0], measured[1]);
        println!("CG25_SCOPED_EDIT legacy(deltas,s1,s2)={legacy:?} scoped={scoped:?}");
        assert!(
            legacy.0 >= 5,
            "fixture should show project-wide rediscovery under legacy ({legacy:?})"
        );
        assert!(
            scoped.0 <= 2,
            "an unrelated edit re-queued {} other sources",
            scoped.0
        );
        assert!(scoped.1 <= legacy.1, "scoped edit used more Drex work");
    }

    #[test]
    fn an_edit_that_makes_a_neighbor_newly_relevant_matches_project_wide_rediscovery() {
        // Meeting now states the offline requirement that conflicts with "Online".
        let body = "App requires complete offline operation.\nThe team meets on Tuesday mornings.";
        let mut graphs = Vec::new();
        for schedule in [pipelined(), scoped(true)] {
            let track = Track::default();
            let r = rig(&track, &IDEAS);
            execute(&r, &schedule, bag()).unwrap();
            edit(&r, "Meeting", body);
            graphs.push(execute(&r, &schedule, bag()).unwrap().graph);
            assert_no_duplicate_dispatch(&r.lab);
        }
        assert_eq!(
            graphs[1], graphs[0],
            "scoped discovery missed what project-wide rediscovery finds"
        );
        assert!(
            graphs[1].iter().any(|e| e.contains("Meeting")),
            "the edit created no relation: {:?}",
            graphs[1]
        );
    }

    #[test]
    fn a_context_change_invalidates_the_previously_valid_relation() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let before = execute(&r, &scoped(true), bag()).unwrap();
        assert!(before
            .graph
            .iter()
            .any(|e| e.starts_with("Contradicts") && e.contains("Offline")));
        edit(
            &r,
            "Offline",
            "App supports a small local cache for drafts.",
        );
        let after = execute(&r, &scoped(true), bag()).unwrap();
        assert!(
            !after
                .graph
                .iter()
                .any(|e| e.starts_with("Contradicts") && e.contains("Offline")),
            "a relation from the superseded revision survived: {:?}",
            after.graph
        );
        assert!(r.lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_claim_relations WHERE json_extract(payload,'$.status')='stale'") > 0,
            "the old relation was not marked stale");
    }

    // -----------------------------------------------------------------------
    // CGv2.5 Phase 1b: native segmentation off the P1 critical path.
    // -----------------------------------------------------------------------
    fn native() -> Knobs<'static> {
        Knobs {
            bag_embed: true,
            native: true,
            ..Default::default()
        }
    }

    #[test]
    fn native_segments_publish_the_same_graph_without_any_generative_extraction() {
        let legacy_track = Track::default();
        let legacy = rig(&legacy_track, &IDEAS);
        let expected = execute(&legacy, &scoped(true), bag()).unwrap();
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let mut schedule = scoped(true);
        schedule.extraction_provider = None;
        let out = execute(&r, &schedule, native()).unwrap();
        assert_eq!(
            track.calls("p1"),
            0,
            "generative extraction ran on the critical path"
        );
        assert!(legacy_track.calls("p1") >= IDEAS.len());
        assert_eq!(
            out.graph, expected.graph,
            "native segmentation changed the fixture graph"
        );
        assert_no_duplicate_dispatch(&r.lab);
        assert_eq!(
            r.lab.store.query_i64_for_test(&format!(
                "SELECT count(*) FROM cg2_claim_projections WHERE extractor='{}'",
                crate::graph_v2::segments::SEGMENTS_VERSION
            )),
            IDEAS.len() as i64
        );
        println!(
            "CG25_SEGMENTS legacy_p1={} native_p1=0 legacy_wall={:?} native_wall={:?}",
            legacy_track.calls("p1"),
            expected.elapsed,
            out.elapsed
        );
    }

    #[test]
    fn an_edit_re_embeds_only_changed_segments() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let mut schedule = scoped(true);
        schedule.extraction_provider = None;
        execute(&r, &schedule, native()).unwrap();
        let before = track.calls("embed_text");
        edit(
            &r,
            "Offline",
            "App requires complete offline operation.\nDrafts are kept locally.",
        );
        execute(&r, &schedule, native()).unwrap();
        // The object document and the new sentence; the unchanged sentence
        // keeps its vector although its claim ID is revision-bound.
        assert_eq!(track.calls("embed_text") - before, 2);
        assert_eq!(track.calls("p1"), 0);
        assert_no_duplicate_dispatch(&r.lab);
    }

    // -----------------------------------------------------------------------
    // CGv2.5 Phase 1c/1d: unified evidence reasoner and tiers.
    // -----------------------------------------------------------------------
    use crate::graph_v2::reasoner::{self as rsn, Reasoner};
    use crate::graph_v2::tiers::{IndependentVerifier, VerifierVerdict};

    #[derive(Default)]
    struct FixtureReasoner {
        calls: AtomicUsize,
        log: Mutex<Vec<rsn::Request>>,
        /// Fail every request with this reason.
        failure: Option<Failure>,
        require_competing_feedback: bool,
        ignore_competing_feedback: bool,
        descriptor: OnceCell<crate::graph_v2::classification::Descriptor>,
    }
    use std::sync::OnceLock as OnceCell;
    impl FixtureReasoner {
        fn failing(reason: Failure) -> Self {
            Self {
                failure: Some(reason),
                ..Default::default()
            }
        }
    }
    fn texts(idea: &rsn::Idea) -> String {
        idea.segments
            .iter()
            .map(|&(s, e)| &idea.body[s..e])
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn first(idea: &rsn::Idea) -> String {
        let (s, e) = idea.segments[0];
        idea.body[s..e].trim_end_matches('.').to_string()
    }
    impl Reasoner for FixtureReasoner {
        fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
            self.descriptor.get_or_init(|| {
                let mut d = descriptor("reasoner", true, ExecutionMode::Local);
                d.provider = "fixture".into();
                d.capability_version = "cg25.reasoner.fixture".into();
                d
            })
        }
        fn reason<'a>(
            &'a self,
            request: &'a rsn::Request,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>>
        {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.log.lock().unwrap().push(request.clone());
                tokio::time::sleep(Duration::from_millis(20)).await;
                if let Some(reason) = self.failure {
                    return Err(ProviderFailure {
                        reason,
                        input_tokens: None,
                        output_tokens: None,
                    });
                }
                let f = texts(&request.focus);
                let partners: Vec<_> = request.partners.iter().enumerate().map(|(i, p)| {
                    let o = texts(&p.idea);
                    let both = |x: &str, y: &str| (f.contains(x) && o.contains(y)) || (f.contains(y) && o.contains(x));
                    let rel = |kind: &str, direction: &str, action: &str| serde_json::json!({
                        "kind": kind, "direction": direction,
                        "focus_quotes": [{"segment": 0, "quote": first(&request.focus)}],
                        "partner_quotes": [{"segment": 0, "quote": first(&p.idea)}],
                        "subject": "same_referent", "action": action, "scope": "same", "conditions": "compatible",
                        "competing": {
                            "kind": if self.require_competing_feedback && (self.ignore_competing_feedback
                                || !p.retry_feedback.iter().any(|reason| reason == "competing_equals_kind"))
                                { kind } else { "none" },
                            "why": "-"
                        }, "uncertainty": "low"});
                    let relations = if both("permanent internet", "complete offline") {
                        vec![rel("contradicts", "symmetric", "opposed_action")]
                    } else if both("optional online sync", "encrypted online sync") {
                        vec![rel("extends", if f.contains("encrypted") { "focus_to_partner" } else { "partner_to_focus" }, "compatible_action")]
                    } else {
                        vec![]
                    };
                    let abstain = if relations.is_empty() { "no_relation" } else { "none" };
                    serde_json::json!({"partner": rsn::alias(i), "relations": relations, "abstain": abstain})
                }).collect();
                Ok(Completion {
                    bytes: serde_json::to_vec(&serde_json::json!({"partners": partners})).unwrap(),
                    reported_model: "reasoner".into(),
                    input_tokens: Some(100),
                    output_tokens: Some(40),
                })
            })
        }
    }

    struct FixtureVerifier(crate::graph_v2::classification::Descriptor, AtomicUsize);
    impl IndependentVerifier for FixtureVerifier {
        fn descriptor(&self) -> &crate::graph_v2::classification::Descriptor {
            &self.0
        }
        fn verify<'a>(
            &'a self,
            _proposal: &'a rsn::Proposal,
            _source: &'a rsn::Idea,
            _target: &'a rsn::Idea,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = std::result::Result<VerifierVerdict, Failure>>
                    + Send
                    + 'a,
            >,
        > {
            self.1.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(VerifierVerdict::Supports) })
        }
    }

    fn reasoning(reasoner: &Arc<FixtureReasoner>) -> Schedule {
        let mut schedule = scoped(true);
        schedule.extraction_provider = None;
        schedule.reasoner = Some(reasoner.clone());
        schedule
    }

    fn tiers(lab: &Lab, titles: &BTreeMap<String, &str>) -> Vec<String> {
        let c = lab.store.connection.lock().unwrap();
        let mut q = c.prepare("SELECT kind, tier, source_object, target_object, json_extract(payload,'$.agreement.held_by'), direction FROM cg25_relations ORDER BY 1,2").unwrap();
        let mut out: Vec<String> = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .unwrap()
            .map(|r| {
                let (k, t, s, d, h, dir) = r.unwrap();
                let mut ends = [titles[&s], titles[&d]];
                if dir == "symmetric" {
                    ends.sort();
                }
                format!("{k}|{t}|{}->{}|{}", ends[0], ends[1], h.unwrap_or_default())
            })
            .collect();
        out.sort();
        out
    }

    fn no_repeated_reasoner_dispatch(lab: &Lab, reasoner: &FixtureReasoner) {
        // Every unordered idea revision pair was sent at most once.
        let mut seen = BTreeSet::new();
        for request in reasoner.log.lock().unwrap().iter() {
            for p in &request.partners {
                let mut key = [
                    (&request.focus.object, &request.focus.revision),
                    (&p.idea.object, &p.idea.revision),
                ];
                key.sort();
                assert!(
                    seen.insert(format!("{key:?}")),
                    "idea pair dispatched twice: {key:?}"
                );
            }
        }
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg25_reasoner_requests WHERE state='in_flight'"
            ),
            0
        );
    }

    #[test]
    fn drex_upgrade_releases_failed_pair_ownership_and_dispatches_to_the_new_model() {
        use crate::graph_v2::drex_calibration::{MODEL, PREVIOUS_MODEL};

        let lab = Lab::new();
        let project = create(&lab, 0);
        lab.object(&project, "idea", "A", "App requires permanent internet.");
        lab.object(
            &project,
            "idea",
            "B",
            "App requires complete offline operation.",
        );
        lab.store.enroll_evolution(&project).unwrap();
        let previous = Semantic {
            failure: Some(Failure::ModelMismatch),
            ..Semantic::new(PREVIOUS_MODEL, false)
        };
        let current = Semantic::new(MODEL, true);
        let two = Semantic::new("two", true);
        let mut pipeline = Pipeline {
            notices: None,
            extractor: Some(&crate::graph_v2::segments::SegmentExtractor),
            one: &previous,
            two: &two,
            verifier: None,
            embedding: Some(&Embed(identity(0))),
            semantic: &fixture_policy(),
            retrieval: &Default::default(),
            stage: None,
            cloud_index: None,
        };
        let reasoner = Arc::new(FixtureReasoner::default());
        let schedule = reasoning(&reasoner);
        let drain_queue = |pipeline: &Pipeline<'_>| {
            for _ in 0..20 {
                let Some(due) = lab.store.app_graph_next_work(&project).unwrap() else {
                    return;
                };
                run(lab.store.step_evolution_with(
                    &project,
                    due,
                    pipeline,
                    &AtomicBool::new(false),
                    &schedule,
                ))
                .unwrap();
            }
            panic!("job intake did not settle");
        };
        drain_queue(&pipeline);
        let requests = lab
            .store
            .query_i64_for_test("SELECT count(*) FROM cg2_semantic_requests");
        assert!(requests > 0);
        assert!(lab.store.evolution_progress(&project).unwrap().can_resume);

        // Reproduce the earlier recovery attempt: advance the source clock
        // while the old run still owns the pair, so planning defers it again.
        lab.store.execute_sql_for_test(
            "UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'",
        );
        pipeline.one = &current;
        drain_queue(&pipeline);
        assert_eq!(current.calls.load(Ordering::SeqCst), 0);
        assert!(lab.store.evolution_progress(&project).unwrap().can_resume);

        lab.store
            .resume_previous_drex_model_failures(&project)
            .unwrap();
        lab.store
            .resume_previous_drex_model_failures(&project)
            .unwrap();
        assert_eq!(
            lab.store
                .query_i64_for_test("SELECT count(*) FROM cg2_semantic_requests"),
            requests
        );
        drain_queue(&pipeline);
        assert!(current.calls.load(Ordering::SeqCst) > 0);
        assert!(reasoner.calls.load(Ordering::SeqCst) > 0);
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_semantic_requests WHERE state='finished'
                 AND json_extract(accounting,'$.failure')='model_mismatch'"
            ),
            requests
        );
    }

    #[test]
    fn reasoner_mode_publishes_evidence_relations_without_s2_p1_or_p4() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let reasoner = Arc::new(FixtureReasoner::default());
        execute(&r, &reasoning(&reasoner), native()).unwrap();
        assert_eq!(track.calls("s2"), 0, "S2 ran in reasoner mode");
        assert_eq!(track.calls("p1"), 0);
        assert_eq!(
            r.lab
                .store
                .query_i64_for_test("SELECT count(*) FROM cg2_verification_attempts"),
            0,
            "P4 ran"
        );
        let got = tiers(&r.lab, &r.titles);
        // Drex says no_relation for everything here: visible disagreement, Possible.
        assert_eq!(
            got,
            vec![
                "contradicts|possible|Offline->Online|drex_disagrees".to_string(),
                "extends|possible|Encrypted sync->Sync|drex_disagrees".to_string(),
            ],
            "{got:?}"
        );
        no_repeated_reasoner_dispatch(&r.lab, &reasoner);
        let pairs = r
            .lab
            .store
            .query_i64_for_test("SELECT count(*) FROM cg25_idea_pairs");
        let sent: usize = reasoner
            .log
            .lock()
            .unwrap()
            .iter()
            .map(|q| q.partners.len())
            .sum();
        assert_eq!(pairs as usize, sent);
        assert!(
            reasoner.calls.load(Ordering::SeqCst) < sent.max(1) + 1,
            "partners were batched per focus"
        );
        assert!(
            r.lab
                .store
                .query_i64_for_test("SELECT count(*) FROM cg25_idea_pairs WHERE state<>'resolved'")
                == 0
        );
        println!(
            "CG25_REASONER requests={} idea_pairs={} s1={}",
            reasoner.calls.load(Ordering::SeqCst),
            pairs,
            track.calls("s1")
        );
    }

    #[test]
    fn drex_agreement_and_the_independent_verifier_set_tiers() {
        // Drex agrees: extends becomes Agreed; contradicts (high-impact) is held.
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let reasoner = Arc::new(FixtureReasoner::default());
        execute(
            &r,
            &reasoning(&reasoner),
            Knobs {
                drex_labels: true,
                ..native()
            },
        )
        .unwrap();
        assert_eq!(
            tiers(&r.lab, &r.titles),
            vec![
                "contradicts|possible|Offline->Online|high_impact_verification_required"
                    .to_string(),
                "extends|agreed|Encrypted sync->Sync|".to_string(),
            ]
        );
        // With an independent verifier both reach Agreed, never Confirmed.
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let reasoner = Arc::new(FixtureReasoner::default());
        let mut d = descriptor("verifier", false, ExecutionMode::Local);
        d.provider = "fixture".into();
        let verifier = Arc::new(FixtureVerifier(d, AtomicUsize::new(0)));
        let mut schedule = reasoning(&reasoner);
        schedule.verifier = Some(verifier.clone());
        execute(
            &r,
            &schedule,
            Knobs {
                drex_labels: true,
                ..native()
            },
        )
        .unwrap();
        assert_eq!(
            tiers(&r.lab, &r.titles),
            vec![
                "contradicts|agreed|Offline->Online|".to_string(),
                "extends|agreed|Encrypted sync->Sync|".to_string(),
            ]
        );
        assert_eq!(verifier.1.load(Ordering::SeqCst), 2);
        assert_eq!(
            r.lab
                .store
                .query_i64_for_test("SELECT count(*) FROM cg25_relation_history"),
            2
        );
        // Confirmed only by explicit user acceptance; a re-run never overwrites it.
        let ids: Vec<String> = {
            let c = r.lab.store.connection.lock().unwrap();
            let mut q = c
                .prepare("SELECT id FROM cg25_relations ORDER BY kind")
                .unwrap();
            q.query_map([], |row| row.get(0))
                .unwrap()
                .map(|x| x.unwrap())
                .collect()
        };
        assert_eq!(
            r.lab
                .store
                .decide_cg25_relation(&r.project, &ids[0], true)
                .unwrap(),
            "confirmed"
        );
        assert_eq!(
            r.lab
                .store
                .decide_cg25_relation(&r.project, &ids[1], false)
                .unwrap(),
            "rejected"
        );
        assert!(
            r.lab
                .store
                .decide_cg25_relation(&r.project, &ids[0], true)
                .is_err(),
            "decided twice"
        );
        assert_eq!(
            tiers(&r.lab, &r.titles),
            vec![
                "contradicts|confirmed|Offline->Online|".to_string(),
                "extends|rejected|Encrypted sync->Sync|".to_string(),
            ]
        );
        // Read projection: all seven kinds advertised, tiers, evidence quotes,
        // and Related neighbors computed from object vectors alone.
        let view = r.lab.store.cg25_view(&r.project).unwrap();
        assert_eq!(view.kinds.len(), 7);
        // Rejected relations are hidden from the projection.
        assert_eq!(view.relations.len(), 1);
        assert!(view.relations.iter().all(|v| v.tier == "confirmed"
            && !v.source.quotes.is_empty()
            && !v.target.quotes.is_empty()));
        let titled = |o: &str| r.titles[o];
        assert!(
            view.related
                .iter()
                .any(|e| [titled(&e.a), titled(&e.b)].contains(&"Sync")
                    && [titled(&e.a), titled(&e.b)].contains(&"Encrypted sync")),
            "related neighbors missing: {:?}",
            view.related
        );
        assert!(view
            .related
            .iter()
            .all(|e| e.similarity >= crate::storage::graph_v25_scoped::RELEVANCE_MIN));
    }

    #[test]
    fn rejected_reasoner_proposal_retries_with_feedback_and_publishes() {
        let track = Track::default();
        let r = rig(&track, &IDEAS[2..4]);
        let store = &r.lab.store;
        for object in r.titles.keys() {
            run(store.project_graph_claims(
                &r.project,
                object,
                &crate::graph_v2::segments::SegmentExtractor,
            ))
            .unwrap();
        }
        run(store.reconcile_graph_index(
            &r.project,
            "",
            &Embed(identity(0)),
            &IndexBudget {
                max_objects: 10,
                max_requests: 10,
                max_input_tokens: 24_576,
                max_cost_microusd: None,
                rate: None,
            },
            &AtomicBool::new(false),
        ))
        .unwrap();

        let rejecting = Arc::new(FixtureReasoner {
            require_competing_feedback: true,
            ignore_competing_feedback: true,
            ..FixtureReasoner::default()
        });
        execute(&r, &reasoning(&rejecting), native()).unwrap();
        assert!(rejecting
            .log
            .lock()
            .unwrap()
            .iter()
            .any(|request| { request.partners[0].retry_feedback == ["competing_equals_kind"] }));
        assert!(!store.reasoner_repair_available(&r.project).unwrap());
        assert!(tiers(&r.lab, &r.titles).is_empty());

        // An older exhausted job has the same rejected answer but no record
        // of repair feedback being sent. It is eligible for one new job.
        store.execute_sql_for_test(
            "UPDATE cg25_reasoner_requests
            SET partners=json_remove(partners,'$[0].retry_feedback')
            WHERE id IN (SELECT owner_request FROM cg25_idea_pairs WHERE state='failed')",
        );
        assert!(store.reasoner_repair_available(&r.project).unwrap());
        let classifier_calls = track.calls("s1");
        store
            .resume_unrepaired_reasoner_sources(&r.project)
            .unwrap();
        assert!(!store.reasoner_repair_available(&r.project).unwrap());
        let repairing = Arc::new(FixtureReasoner {
            require_competing_feedback: true,
            ..FixtureReasoner::default()
        });
        execute(&r, &reasoning(&repairing), native()).unwrap();
        assert_eq!(track.calls("s1"), classifier_calls);
        let requests = repairing.log.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            rsn::wire_input(&requests[0])["partners"][0]["retry_feedback"],
            serde_json::json!(["competing_equals_kind"])
        );
        assert_eq!(
            tiers(&r.lab, &r.titles),
            vec!["contradicts|possible|Offline->Online|drex_disagrees".to_string()]
        );
        assert_eq!(
            store
                .evolution_progress(&r.project)
                .unwrap()
                .incomplete_sources,
            0
        );
    }

    #[test]
    fn pairs_resolved_by_a_retired_reasoner_are_judged_again_once() {
        let track = Track::default();
        let r = rig(&track, &IDEAS[2..4]);
        let store = &r.lab.store;
        let first = Arc::new(FixtureReasoner::default());
        execute(&r, &reasoning(&first), native()).unwrap();
        assert_eq!(first.calls.load(Ordering::SeqCst), 1);
        // The current version owns every pair: nothing to judge again.
        assert!(!store.reasoner_repair_available(&r.project).unwrap());

        // The same pairs, resolved by a version whose predicates have changed.
        store.execute_sql_for_test(
            "UPDATE cg25_reasoner_requests SET operation='cg25.reasoner.luna.2.prerequisite.1'",
        );
        assert!(store.reasoner_repair_available(&r.project).unwrap());
        let classifier_calls = track.calls("s1");
        store
            .resume_unrepaired_reasoner_sources(&r.project)
            .unwrap();
        let current = Arc::new(FixtureReasoner::default());
        execute(&r, &reasoning(&current), native()).unwrap();
        assert_eq!(
            track.calls("s1"),
            classifier_calls,
            "Drex is not asked again"
        );
        assert_eq!(
            current.calls.load(Ordering::SeqCst),
            1,
            "the pair reached the reasoner"
        );
        assert_eq!(
            tiers(&r.lab, &r.titles),
            vec!["contradicts|possible|Offline->Online|drex_disagrees".to_string()]
        );
        // Re-owned by the current version, so it is not offered again.
        assert!(!store.reasoner_repair_available(&r.project).unwrap());
        assert_eq!(
            store
                .query_i64_for_test("SELECT count(*) FROM cg25_idea_pairs WHERE state<>'resolved'"),
            0
        );
    }

    #[test]
    fn pairs_a_retired_reasoner_failed_to_validate_are_judged_again_once() {
        // Seen in the app: a correct contradiction was rejected by a native
        // check twice (first answer and its repair), leaving the pair failed
        // with no retry left. A later version with the fixed check gets one try.
        let track = Track::default();
        let r = rig(&track, &IDEAS[2..4]);
        let store = &r.lab.store;
        let first = Arc::new(FixtureReasoner::default());
        execute(&r, &reasoning(&first), native()).unwrap();
        store.execute_sql_for_test("UPDATE cg25_idea_pairs SET state='failed'");
        // Not retryable under the current version: its repair was already sent.
        store.execute_sql_for_test(
            "UPDATE cg25_reasoner_requests SET partners=json_set(partners,'$[0].retry_feedback',json('[\"contradiction_type_mismatch\"]'))",
        );
        assert!(!store.reasoner_repair_available(&r.project).unwrap());

        store.execute_sql_for_test(
            "UPDATE cg25_reasoner_requests SET operation='cg25.reasoner.luna.2.prerequisite.4'",
        );
        assert!(store.reasoner_repair_available(&r.project).unwrap());
        store
            .resume_unrepaired_reasoner_sources(&r.project)
            .unwrap();
        let current = Arc::new(FixtureReasoner::default());
        execute(&r, &reasoning(&current), native()).unwrap();
        assert_eq!(
            current.calls.load(Ordering::SeqCst),
            1,
            "the failed pair reached the reasoner"
        );
        assert_eq!(
            store.query_i64_for_test("SELECT count(*) FROM cg25_idea_pairs WHERE state='resolved'"),
            1,
            "the new answer resolved it"
        );
        assert!(!store.reasoner_repair_available(&r.project).unwrap());
    }

    #[test]
    fn an_unknown_reasoner_attempt_is_never_resent() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let failing = Arc::new(FixtureReasoner::failing(Failure::UnknownAttempt));
        execute(&r, &reasoning(&failing), native()).unwrap();
        let sent = failing.calls.load(Ordering::SeqCst);
        assert!(sent > 0);
        assert_eq!(
            r.lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg25_reasoner_requests WHERE state='uncertain'"
            ) as usize,
            sent
        );
        // A later healthy run never redispatches the uncertain pairs.
        let healthy = Arc::new(FixtureReasoner::default());
        r.lab.store.enroll_evolution(&r.project).unwrap();
        execute(&r, &reasoning(&healthy), native());
        assert_eq!(
            healthy.calls.load(Ordering::SeqCst),
            0,
            "uncertain pairs were resent"
        );
        assert!(tiers(&r.lab, &r.titles).is_empty());
        no_repeated_reasoner_dispatch(&r.lab, &failing);
    }

    #[test]
    fn a_definite_reasoner_failure_releases_pairs_and_an_edit_rebinds_revisions() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let failing = Arc::new(FixtureReasoner::failing(Failure::Unavailable));
        execute(&r, &reasoning(&failing), native()).unwrap();
        assert!(
            r.lab
                .store
                .query_i64_for_test("SELECT count(*) FROM cg25_idea_pairs WHERE state='failed'")
                > 0
        );
        // Editing Offline creates new revision pairs; the healthy reasoner
        // publishes against the new revision and the relation set is current.
        let healthy = Arc::new(FixtureReasoner::default());
        edit(
            &r,
            "Offline",
            "App requires complete offline operation.\nDrafts are kept locally.",
        );
        execute(&r, &reasoning(&healthy), native()).unwrap();
        let got = tiers(&r.lab, &r.titles);
        assert!(
            got.iter()
                .any(|t| t.starts_with("contradicts|possible|Offline->Online|")),
            "{got:?}"
        );
        assert_eq!(r.lab.store.stale_cg25_relations(&r.project).unwrap(), 0);
        no_repeated_reasoner_dispatch(&r.lab, &healthy);
        // A further edit stales the published relation, with history.
        edit(
            &r,
            "Online",
            "App requires permanent internet access at all times.",
        );
        assert!(r.lab.store.stale_cg25_relations(&r.project).unwrap() >= 1);
        assert!(
            r.lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg25_relation_history WHERE tier='stale'"
            ) >= 1
        );
    }

    /// Relations missing after a cancel/resume are acceptable only when an S1
    /// request was cut off mid-flight: unknown attempts are never resent
    /// automatically, so their claim pairs wait for an explicit review.
    fn missing_only_behind_unknown_attempts(lab: &Lab, got: usize) -> bool {
        got == 2
            || lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_semantic_requests WHERE state='uncertain'",
            ) > 0
    }
    #[test]
    fn cancelling_reasoner_mode_resumes_without_repeating_a_successful_dispatch() {
        let track = Track::default();
        let r = rig(&track, &IDEAS);
        let first = Arc::new(FixtureReasoner::default());
        let _ = execute(
            &r,
            &reasoning(&first),
            Knobs {
                stop_after: Some(Duration::from_millis(300)),
                ..native()
            },
        );
        let second = Arc::new(FixtureReasoner::default());
        r.lab.store.resume_cancelled_evolution(&r.project).unwrap();
        execute(&r, &reasoning(&second), native()).unwrap();
        // Together, the two runs sent every idea pair at most once.
        let combined = FixtureReasoner::default();
        combined
            .log
            .lock()
            .unwrap()
            .extend(first.log.lock().unwrap().iter().cloned());
        combined
            .log
            .lock()
            .unwrap()
            .extend(second.log.lock().unwrap().iter().cloned());
        no_repeated_reasoner_dispatch(&r.lab, &combined);
        let got = tiers(&r.lab, &r.titles);
        // D7: an S1 request cut off by the cancel is an unknown attempt and is
        // never resent automatically; only then may a relation be missing.
        assert!(
            missing_only_behind_unknown_attempts(&r.lab, got.len()),
            "{got:?}"
        );
        println!(
            "CG25_REASONER_CANCEL first={} second={}",
            first.calls.load(Ordering::SeqCst),
            second.calls.load(Ordering::SeqCst)
        );
    }

    /// Qualification defect D1: with dense partner sets and 8 concurrent jobs,
    /// a stale job bumped its own generation, staling every job whose plan
    /// clocks included it, which bumped theirs in turn (a never-ending
    /// cascade). The driver must drain and every source must plan.
    #[test]
    fn reasoner_mode_with_dense_partners_does_not_livelock_on_stale_cascades() {
        let ideas: Vec<(&'static str, &'static str)> = (0..40)
            .map(|i| {
                let title: &'static str = Box::leak(format!("Dense {i}").into_boxed_str());
                let body: &'static str = Box::leak(format!(
                    "The shared workflow ledger records owner {} and checkpoint {}. Agents replay the queue for topic {}.",
                    i % 5, i % 7, i % 3).into_boxed_str());
                (title, body)
            })
            .collect();
        let track = Track::default();
        let r = rig(&track, &ideas);
        let reasoner = Arc::new(FixtureReasoner::default());
        let mut schedule = reasoning(&reasoner);
        schedule.max_running = 8;
        let out = execute(
            &r,
            &schedule,
            Knobs {
                abandon_after: Some(Duration::from_secs(600)),
                ..native()
            },
        );
        let stale = r
            .lab
            .store
            .query_i64_for_test("SELECT count(*) FROM cg2_evolution_jobs WHERE state='stale'");
        let planned = r.lab.store.query_i64_for_test(
            "SELECT count(DISTINCT object_id) FROM cg2_evolution_jobs WHERE plan IS NOT NULL",
        );
        println!(
            "CG25_DENSE drained={} stale={stale} planned={planned} reasoner={}",
            out.is_some(),
            reasoner.calls.load(Ordering::SeqCst)
        );
        {
            let c = r.lab.store.connection.lock().unwrap();
            let mut q = c.prepare("SELECT value, count(*) FROM cg2_evolution_jobs j, json_each(j.diagnostic,'$.reasons') WHERE j.state='stale' GROUP BY 1 ORDER BY 2 DESC LIMIT 12").unwrap();
            let reasons: Vec<(String, i64)> = q
                .query_map([], |x| Ok((x.get(0)?, x.get(1)?)))
                .unwrap()
                .map(|x| x.unwrap())
                .collect();
            let mut q = c.prepare("SELECT coalesce(cause,'-'), sum(generation) FROM cg2_evolution_sources GROUP BY 1").unwrap();
            let causes: Vec<(String, i64)> = q
                .query_map([], |x| Ok((x.get(0)?, x.get(1)?)))
                .unwrap()
                .map(|x| x.unwrap())
                .collect();
            let epochs: (i64, i64) = c
                .query_row(
                    "SELECT generation, discovery_epoch FROM cg2_evolution_projects",
                    [],
                    |x| Ok((x.get(0)?, x.get(1)?)),
                )
                .unwrap();
            println!("CG25_DENSE_REASONS {reasons:?} causes={causes:?} project(generation,discovery_epoch)={epochs:?}");
        }
        // The cascade signature: plans fenced out by a changed clock that was
        // not the source's own projection publication.
        let cascade = r.lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_evolution_jobs j WHERE j.state='stale'
              AND EXISTS(SELECT 1 FROM json_each(j.diagnostic,'$.reasons') WHERE value='source_or_lease_changed')
              AND NOT EXISTS(SELECT 1 FROM json_each(j.diagnostic,'$.reasons') WHERE value='claim_projection_published')");
        println!("CG25_DENSE_CASCADE {cascade}");
        assert!(
            out.is_some(),
            "the driver did not drain within 600 s (stale={stale}, planned={planned})"
        );
        assert_eq!(planned, 40, "every source plans");
        assert_eq!(cascade, 0, "stale cascade through partner clocks");
        // D8: no source ends Partial merely because its escalations were
        // reasoned by another job or its candidate set was capped.
        let partial_latest = r.lab.store.query_i64_for_test(
            "SELECT count(*) FROM cg2_evolution_jobs j WHERE j.state='partial' AND j.rowid=(SELECT max(rowid) FROM cg2_evolution_jobs k WHERE k.object_id=j.object_id)
              AND coalesce(json_extract(j.diagnostic,'$.coverage.missing_vectors'),0)=0
              AND coalesce(json_extract(j.diagnostic,'$.coverage.partial_claims'),0)=0");
        if partial_latest > 0 {
            let c = r.lab.store.connection.lock().unwrap();
            let mut q = c.prepare("SELECT j.attempt, json_remove(j.diagnostic,'$.discovery','$.alignment','$.negative_audit','$.index') FROM cg2_evolution_jobs j WHERE j.state='partial' AND j.rowid=(SELECT max(rowid) FROM cg2_evolution_jobs k WHERE k.object_id=j.object_id) LIMIT 3").unwrap();
            for row in q
                .query_map([], |x| Ok((x.get::<_, i64>(0)?, x.get::<_, String>(1)?)))
                .unwrap()
            {
                println!("CG25_PARTIAL {:?}", row.unwrap());
            }
        }
        assert_eq!(
            partial_latest, 0,
            "sources reported incomplete after a complete analysis"
        );
        assert!(stale < 200, "stale jobs {stale} for 40 sources");
        no_repeated_reasoner_dispatch(&r.lab, &reasoner);
    }

    /// D7 investigation: cancel at many instants, resume, and check the same
    /// invariants as `cancelling_reasoner_mode_resumes…`.
    #[test]
    #[ignore = "D7 sweep; run explicitly"]
    fn d7_cancellation_sweep() {
        let mut failures = Vec::new();
        let only: Option<u64> = std::env::var("D7_MS").ok().map(|v| v.parse().unwrap());
        let lo: u64 = std::env::var("D7_LO")
            .ok()
            .map_or(25, |v| v.parse().unwrap());
        let hi: u64 = std::env::var("D7_HI")
            .ok()
            .map_or(1500, |v| v.parse().unwrap());
        for ms in (25..=1500)
            .step_by(25)
            .filter(|m| only.is_none_or(|o| o == *m) && *m >= lo && *m <= hi)
        {
            let result = std::panic::catch_unwind(|| {
                let track = Track::default();
                let r = rig(&track, &IDEAS);
                let first = Arc::new(FixtureReasoner::default());
                let _ = execute(
                    &r,
                    &reasoning(&first),
                    Knobs {
                        stop_after: Some(Duration::from_millis(ms)),
                        ..native()
                    },
                );
                let second = Arc::new(FixtureReasoner::default());
                r.lab.store.resume_cancelled_evolution(&r.project).unwrap();
                execute(&r, &reasoning(&second), native()).unwrap();
                let combined = FixtureReasoner::default();
                combined
                    .log
                    .lock()
                    .unwrap()
                    .extend(first.log.lock().unwrap().iter().cloned());
                combined
                    .log
                    .lock()
                    .unwrap()
                    .extend(second.log.lock().unwrap().iter().cloned());
                no_repeated_reasoner_dispatch(&r.lab, &combined);
                let got = tiers(&r.lab, &r.titles);
                let pairs: Vec<(String, i64)> = {
                    let c = r.lab.store.connection.lock().unwrap();
                    let mut q = c
                        .prepare("SELECT state, count(*) FROM cg25_idea_pairs GROUP BY 1")
                        .unwrap();
                    q.query_map([], |x| Ok((x.get(0)?, x.get(1)?)))
                        .unwrap()
                        .map(|x| x.unwrap())
                        .collect()
                };
                if got.len() != 2 {
                    let c = r.lab.store.connection.lock().unwrap();
                    let mut q = c.prepare("SELECT created_at, state, focus_object, partners, response FROM cg25_reasoner_requests ORDER BY created_at").unwrap();
                    for row in q
                        .query_map([], |x| {
                            Ok((
                                x.get::<_, String>(0)?,
                                x.get::<_, String>(1)?,
                                x.get::<_, String>(2)?,
                                x.get::<_, String>(3)?,
                                x.get::<_, Option<String>>(4)?,
                            ))
                        })
                        .unwrap()
                    {
                        let (at, st, focus, partners, resp) = row.unwrap();
                        let names: Vec<_> =
                            serde_json::from_str::<Vec<serde_json::Value>>(&partners)
                                .unwrap()
                                .iter()
                                .map(|p| r.titles[p["object"].as_str().unwrap()])
                                .collect();
                        let o: serde_json::Value = resp
                            .as_deref()
                            .map(|x| serde_json::from_str(x).unwrap())
                            .unwrap_or_default();
                        println!(
                            "D7_REQ {at} {st} focus={} partners={names:?} proposals={} failure={}",
                            r.titles[focus.as_str()],
                            o["outcome"]["proposals"].as_array().map_or(0, |a| a.len()),
                            o["failure"]
                        );
                    }
                    let mut q = c.prepare("SELECT j.object_id, j.state, j.attempt, json_extract(j.diagnostic,'$.reasons'), json_extract(j.plan,'$.run') FROM cg2_evolution_jobs j ORDER BY j.rowid").unwrap();
                    for row in q
                        .query_map([], |x| {
                            Ok((
                                x.get::<_, String>(0)?,
                                x.get::<_, String>(1)?,
                                x.get::<_, i64>(2)?,
                                x.get::<_, Option<String>>(3)?,
                                x.get::<_, Option<String>>(4)?,
                            ))
                        })
                        .unwrap()
                    {
                        let (o, st, att, reasons, run) = row.unwrap();
                        if ["Online", "Offline", "Sync", "Encrypted sync"]
                            .contains(&r.titles[o.as_str()])
                        {
                            println!(
                                "D7_JOB {} {st} att={att} run={} {}",
                                r.titles[o.as_str()],
                                run.as_deref().map_or("-", |x| &x[..8]),
                                reasons.unwrap_or_default()
                            );
                        }
                    }
                    let mut q = c.prepare("SELECT p.run_id, json_extract(o.payload,'$.input.a.snapshot.title'), json_extract(o.payload,'$.input.b.snapshot.title'), json_extract(o.payload,'$.one') IS NOT NULL, json_extract(o.payload,'$.effective.judgement.verdict.detail.outcome') FROM cg2_evolution_pairs p JOIN cg2_semantic_observations o ON o.run_id=p.run_id AND o.candidate_id=p.candidate_id").unwrap();
                    for row in q
                        .query_map([], |x| {
                            Ok((
                                x.get::<_, String>(0)?,
                                x.get::<_, String>(1)?,
                                x.get::<_, String>(2)?,
                                x.get::<_, bool>(3)?,
                                x.get::<_, Option<String>>(4)?,
                            ))
                        })
                        .unwrap()
                    {
                        let (run, a, b, one, eff) = row.unwrap();
                        if (a == "Online" && b == "Offline")
                            || (a == "Offline" && b == "Online")
                            || (a.contains("ync") && b.contains("ync"))
                        {
                            println!(
                                "D7_OWNER run={} {a}<->{b} s1={one} effective={eff:?}",
                                &run[..8]
                            );
                        }
                    }
                    let mut q = c.prepare("SELECT low_object, high_object, state, owner_request FROM cg25_idea_pairs").unwrap();
                    for row in q
                        .query_map([], |x| {
                            Ok((
                                x.get::<_, String>(0)?,
                                x.get::<_, String>(1)?,
                                x.get::<_, String>(2)?,
                                x.get::<_, String>(3)?,
                            ))
                        })
                        .unwrap()
                    {
                        let (a, b, st, owner) = row.unwrap();
                        let names = [r.titles[a.as_str()], r.titles[b.as_str()]];
                        if names
                            .iter()
                            .any(|n| ["Online", "Offline", "Sync", "Encrypted sync"].contains(n))
                            && names
                                .iter()
                                .filter(|n| {
                                    ["Online", "Offline", "Sync", "Encrypted sync"].contains(n)
                                })
                                .count()
                                == 2
                        {
                            println!("D7_PAIR {names:?} {st} owner={}", &owner[..8]);
                        }
                    }
                }
                assert!(
                    missing_only_behind_unknown_attempts(&r.lab, got.len()),
                    "relations after resume {got:?}; pairs {pairs:?}; first={} second={}",
                    first.calls.load(Ordering::SeqCst),
                    second.calls.load(Ordering::SeqCst)
                );
            });
            if let Err(e) = result {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                failures.push(format!("{ms} ms: {msg}"));
            }
        }
        println!("D7_SWEEP failures={} {:#?}", failures.len(), failures);
        assert!(failures.is_empty());
    }
}
