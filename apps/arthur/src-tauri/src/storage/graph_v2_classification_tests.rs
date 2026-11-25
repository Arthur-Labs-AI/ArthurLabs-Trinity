use super::*;
use crate::graph_v2::benchmark::{load_corpus, GoldObject};
use crate::graph_v2::decision::{EscalationReason, Verdict};
use crate::graph_v2::ontology::{Direction, Label, RelationKind};
use crate::graph_v2::project::ExecutionMode;
use crate::graph_v2_classification_runtime::execute;
use crate::providers::graph_embedding::OPTIONS;
use crate::recall::testing::{run, Lab};

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const TRAIN: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-train.json");
const DEV: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-development.json");

pub(crate) fn descriptor(model: &str, reasoning: bool, mode: ExecutionMode) -> Descriptor {
    Descriptor {
        provider: "fixture".into(),
        model: model.into(),
        revision: Some("fixture.1".into()),
        mode,
        capability_version: "fixture-json.1".into(),
        reasoning,
        structured: true,
        max_batch: 8,
        max_input_bytes: 262144,
        max_output_tokens: 2048,
        input_microusd_per_million: 1,
        output_microusd_per_million: 1,
    }
}
pub(in crate::storage) fn policy(one: &Descriptor) -> Policy {
    Policy {
        version: "test-policy.1".into(),
        seed: 19,
        audit_ppm: BTreeMap::from([("routine".into(), 1_000_000)]),
        high_risk: BTreeSet::from([
            RelationKind::Contradicts,
            RelationKind::Supersedes,
            RelationKind::DependsOn,
        ]),
        calibration: Some(Calibration {
            descriptor: one.key(),
            version: "scripted-calibration.1".into(),
            low_risk_min: 0.9,
            negative_min: 0.95,
            bins: vec![(0.0, 0.1), (0.8, 0.98)],
            drex_selective: None,
        }),
        previous_error_claims: BTreeSet::new(),
        max_requests: 32,
        max_tokens: 2_000_000,
        max_cost_microusd: 1000,
        max_retries: 1,
    }
}
pub(in crate::storage) fn store_seed(lab: &Lab, project: &str, object: &GoldObject) -> String {
    let raw = &object.snapshot;
    let id = lab.object(
        project,
        "idea",
        &raw.title,
        if raw.body.is_empty() {
            &raw.title
        } else {
            &raw.body
        },
    );
    let input = lab.store.graph_claim_source(project, &id).unwrap();
    let mut extraction = object.extraction.clone();
    extraction.key = input.snapshot().key.clone();
    lab.store
        .save_graph_claims(&input, "gold-fixture.1", extraction)
        .unwrap();
    id
}
pub(crate) fn pair_inputs(lab: &Lab, index: usize) -> (String, Vec<Input>) {
    let corpus = load_corpus(TRAIN).unwrap();
    let snapshot = &corpus.projects[index].checkpoints[0];
    let identity = OPTIONS[0].identity("2026-11-18T00:00:00Z".into());
    let project = lab
        .store
        .create_graph_project("Semantic fixtures", &identity, false)
        .unwrap();
    let ids: Vec<_> = snapshot
        .objects
        .iter()
        .map(|object| store_seed(lab, &project.id, object))
        .collect();
    let discovery = lab
        .store
        .discover_graph_candidates(
            &project.id,
            &ids[0],
            &Default::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
    let inputs = lab
        .store
        .classification_inputs(&discovery, "test-policy.1")
        .unwrap();
    assert_eq!(inputs.len(), 1);
    (project.id, inputs)
}
pub(in crate::storage) fn answer(input: &Input, label: Label) -> Answer {
    let (outcome, kind, direction) = match label {
        Label::Relation { kind, direction } => (Outcome::Relation, Some(kind), Some(direction)),
        Label::NoRelation {} => (Outcome::NoRelation, None, None),
    };
    let evidence = if outcome == Outcome::Relation {
        [Side::A, Side::B]
            .into_iter()
            .flat_map(|side| {
                let source = if side == Side::A { &input.a } else { &input.b };
                (0..source.claim.anchors.len()).map(move |index| AnchorRef {
                    side,
                    context: false,
                    index,
                })
            })
            .collect()
    } else {
        vec![]
    };
    let applicability = [Side::A, Side::B]
        .into_iter()
        .flat_map(|side| {
            let source = if side == Side::A { &input.a } else { &input.b };
            let context = (0..source.claim.context.len()).map(move |index| AnchorRef {
                side,
                context: true,
                index,
            });
            let assertions = (0..source.claim.anchors.len()).map(move |index| AnchorRef {
                side,
                context: false,
                index,
            });
            context.chain(assertions.filter(move |_| outcome == Outcome::NoRelation))
        })
        .collect();
    Answer {
        drex_scores: None,
        reading: None,
        candidate_id: input.pair.id.clone(),
        outcome,
        kind,
        direction,
        evidence,
        applicability,
        confidence: Some(0.99),
        uncertainties: vec![],
        competing_kinds: BTreeSet::new(),
        reason: if outcome == Outcome::NoRelation {
            Reason::NoPredicateApplies
        } else {
            Reason::PredicateSatisfied
        },
    }
}
pub(in crate::storage) enum Script {
    Label(Label),
    Malformed,
    Missing,
    InvalidReference,
    Unavailable,
    Pending,
    Uncertain,
    HugeUsage,
}
pub(in crate::storage) struct Scripted<'a> {
    descriptor: Descriptor,
    script: Script,
    calls: AtomicUsize,
    during: Option<&'a (dyn Fn() + Send + Sync)>,
}
impl Scripted<'_> {
    pub(in crate::storage) fn new(model: &str, reasoning: bool, script: Script) -> Self {
        Self {
            descriptor: descriptor(model, reasoning, ExecutionMode::Local),
            script,
            calls: AtomicUsize::new(0),
            during: None,
        }
    }
}
impl Provider for Scripted<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if let Some(during) = self.during {
                during();
            }
            if matches!(self.script, Script::Pending) {
                std::future::pending::<()>().await;
            }
            if matches!(self.script, Script::Unavailable) {
                return Err(ProviderFailure {
                    reason: Failure::Unavailable,
                    input_tokens: Some(3),
                    output_tokens: Some(0),
                });
            }
            let mut answers = match self.script {
                Script::HugeUsage => request
                    .inputs
                    .iter()
                    .map(|i| answer(i, Label::NO_RELATION))
                    .collect::<Vec<_>>(),
                Script::Label(label) => request
                    .inputs
                    .iter()
                    .map(|i| answer(i, label))
                    .collect::<Vec<_>>(),
                _ => vec![],
            };
            if matches!(self.script, Script::InvalidReference) {
                answers = request
                    .inputs
                    .iter()
                    .map(|i| {
                        let mut a = answer(
                            i,
                            Label::Relation {
                                kind: RelationKind::Supports,
                                direction: Direction::AToB,
                            },
                        );
                        a.evidence[0].index = 999;
                        a
                    })
                    .collect();
            }
            if matches!(self.script, Script::Uncertain) {
                answers = request
                    .inputs
                    .iter()
                    .map(|i| {
                        let mut a = answer(i, Label::NO_RELATION);
                        a.outcome = Outcome::Uncertain;
                        a.reason = Reason::AmbiguousDirection;
                        a
                    })
                    .collect();
            }
            let bytes = if matches!(self.script, Script::Malformed) {
                b"{broken".to_vec()
            } else {
                serde_json::to_vec(&serde_json::json!({"answers":answers})).unwrap()
            };
            Ok(Completion {
                bytes,
                reported_model: self.descriptor.revision.clone().unwrap(),
                input_tokens: Some(if matches!(self.script, Script::HugeUsage) {
                    10_000_000
                } else {
                    10
                }),
                output_tokens: Some(if matches!(self.script, Script::HugeUsage) {
                    10_000_000
                } else {
                    10
                }),
            })
        })
    }
}
fn start(
    lab: &Lab,
    project: &str,
    inputs: &[Input],
    one: &Scripted<'_>,
    two: &Scripted<'_>,
    policy: &Policy,
) -> String {
    lab.store
        .begin_semantic_run(
            "logical-attempt",
            project,
            inputs,
            inputs[0].coverage.clone(),
            policy,
            &one.descriptor,
            &two.descriptor,
        )
        .unwrap()
}

#[test]
fn diagnostic_luna_wire_limit_excludes_local_request_metadata() {
    let lab = Lab::new();
    let (_, mut inputs) = pair_inputs(&lab, 0);
    let descriptor = crate::providers::graph_app::system_two_descriptor();
    inputs[0].project_epoch = "x".repeat(descriptor.max_input_bytes);
    let request = Request {
        id: "0".repeat(64),
        stage: Stage::Two,
        inputs,
        prior: vec![None],
        reasons: vec![vec![]],
    };
    assert!(request_size(&request).unwrap() > descriptor.max_input_bytes);
    assert!(crate::providers::graph_app::system_two_body(&descriptor, &request).is_ok());
}

#[test]
fn s2_wins_all_disagreement_directions_and_does_not_create_edges() {
    for (first, second) in [
        (
            Label::Relation {
                kind: RelationKind::DependsOn,
                direction: Direction::AToB,
            },
            Label::Relation {
                kind: RelationKind::Supports,
                direction: Direction::AToB,
            },
        ),
        (
            Label::NO_RELATION,
            Label::Relation {
                kind: RelationKind::Contradicts,
                direction: Direction::Symmetric,
            },
        ),
        (
            Label::Relation {
                kind: RelationKind::Contradicts,
                direction: Direction::Symmetric,
            },
            Label::NO_RELATION,
        ),
        (
            Label::Relation {
                kind: RelationKind::DependsOn,
                direction: Direction::AToB,
            },
            Label::Relation {
                kind: RelationKind::DependsOn,
                direction: Direction::BToA,
            },
        ),
    ] {
        let lab = Lab::new();
        let fixture = if second == Label::NO_RELATION { 0 } else { 2 };
        let (project, inputs) = pair_inputs(&lab, fixture);
        let one = Scripted::new("one", false, Script::Label(first));
        let two = Scripted::new("two", true, Script::Label(second));
        let policy = policy(&one.descriptor);
        let id = start(&lab, &project, &inputs, &one, &two, &policy);
        let report = run(execute(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false),
        ))
        .unwrap();
        assert_eq!(
            report.observations[0]
                .effective
                .as_ref()
                .unwrap()
                .judgement
                .verdict,
            Verdict::Classified(second)
        );
        assert!(report.observations[0].awaiting_verification);
        assert!(report.partial); // the P2 handoff preserves missing semantic vectors.
        assert!(lab.store.list_relations().unwrap().is_empty());
        let again = run(execute(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false),
        ))
        .unwrap();
        assert_eq!(report.requests, again.requests);
        assert_eq!(one.calls.load(Ordering::Relaxed), 1);
        assert_eq!(two.calls.load(Ordering::Relaxed), 1);
    }
}

#[test]
fn audit_recovery_is_reproducible_and_weighted() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let two = Scripted::new(
        "two",
        true,
        Script::Label(Label::Relation {
            kind: RelationKind::Duplicates,
            direction: Direction::Symmetric,
        }),
    );
    let policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    let metrics = audit_metrics(&report.observations);
    assert_eq!(
        (metrics.eligible, metrics.sampled, metrics.recovered),
        (1, 1, 1)
    );
    assert_eq!(metrics.estimated_false_negative_fraction, Some(1.0));
    let r = report.observations[0].route.as_ref().unwrap();
    assert!(r.reasons.contains(&EscalationReason::NegativeAudit));
    assert_eq!(
        fingerprint(r),
        fingerprint(
            lab.store.semantic_report(&id).unwrap().observations[0]
                .route
                .as_ref()
                .unwrap()
        )
    );
}

#[test]
fn calibrated_routine_agreement_stays_on_s1_and_mismatch_escalates() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = Label::Relation {
        kind: RelationKind::Duplicates,
        direction: Direction::Symmetric,
    };
    let one = Scripted::new("one", false, Script::Label(label));
    let two = Scripted::new("two", true, Script::Label(label));
    let policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(
        report.observations[0]
            .effective
            .as_ref()
            .unwrap()
            .judgement
            .verdict,
        Verdict::Classified(label)
    );
    assert_eq!(two.calls.load(Ordering::Relaxed), 0);
    let mut policy = policy.clone();
    policy.calibration.as_mut().unwrap().descriptor = "wrong-model".into();
    let id = lab
        .store
        .begin_semantic_run(
            "new-policy",
            &project,
            &inputs,
            inputs[0].coverage.clone(),
            &policy,
            &one.descriptor,
            &two.descriptor,
        )
        .unwrap();
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert!(report.observations[0].two.is_some());
}

#[test]
fn invalid_json_missing_batch_ids_and_fabricated_evidence_never_become_no_relation() {
    for script in [
        Script::Malformed,
        Script::Missing,
        Script::InvalidReference,
        Script::Uncertain,
    ] {
        let lab = Lab::new();
        let (project, inputs) = pair_inputs(&lab, 0);
        let one = Scripted::new("one", false, script);
        let two = Scripted::new("two", true, Script::Unavailable);
        let policy = policy(&one.descriptor);
        let id = start(&lab, &project, &inputs, &one, &two, &policy);
        let report = run(execute(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false),
        ))
        .unwrap();
        assert!(report.observations[0].effective.is_none());
        assert!(report.partial);
        assert!(one.calls.load(Ordering::Relaxed) <= 2);
        assert!(two.calls.load(Ordering::Relaxed) <= 2);
    }
}

#[test]
fn budget_exhaustion_and_cloud_permissions_are_independent_of_embedding_consent() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let mut one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let mut two = Scripted::new("two", true, Script::Label(Label::NO_RELATION));
    one.descriptor.mode = ExecutionMode::Cloud;
    two.descriptor.mode = ExecutionMode::Cloud;
    let mut policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    assert!(
        run(execute(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false)
        ))
        .unwrap()
        .partial
    );
    assert_eq!(one.calls.load(Ordering::Relaxed), 0);
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::One, true)
        .unwrap();
    policy.max_requests = 1;
    let id = lab
        .store
        .begin_semantic_run(
            "budget",
            &project,
            &inputs,
            inputs[0].coverage.clone(),
            &policy,
            &one.descriptor,
            &two.descriptor,
        )
        .unwrap();
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(report.requests, 1);
    assert!(report.observations[0].effective.is_none());
    assert_eq!(two.calls.load(Ordering::Relaxed), 0);
    lab.store
        .set_semantic_permission(&project, "fixture", &Stage::Two, true)
        .unwrap();
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(report.observations[0].failure, Some(Failure::Budget));
    assert_eq!(two.calls.load(Ordering::Relaxed), 0);
}

#[test]
fn revoke_or_move_during_response_discards_the_result() {
    for change in 0..3 {
        let lab = Lab::new();
        let (project, inputs) = pair_inputs(&lab, 0);
        let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
        let mut two = Scripted::new("two", true, Script::Label(Label::NO_RELATION));
        two.descriptor.mode = ExecutionMode::Cloud;
        let action = || {
            if change == 1 {
                let p = lab.store.create_project("Destination").unwrap();
                lab.store
                    .move_knowledge_object(&inputs[0].a.snapshot.key.object.0, &p.id)
                    .unwrap();
            } else if change == 2 {
                lab.store
                    .update_object(
                        &inputs[0].a.snapshot.key.object.0,
                        crate::storage::lineage_store::Changes {
                            body: Some("Concurrent revision".into()),
                            ..Default::default()
                        },
                    )
                    .unwrap();
            } else {
                lab.store
                    .set_semantic_permission(&project, "fixture", &Stage::Two, false)
                    .unwrap();
            }
        };
        two.during = Some(&action);
        lab.store
            .set_semantic_permission(&project, "fixture", &Stage::Two, true)
            .unwrap();
        let policy = policy(&one.descriptor);
        let id = start(&lab, &project, &inputs, &one, &two, &policy);
        let result = run(execute(
            &lab.store,
            &id,
            &one,
            &two,
            &AtomicBool::new(false),
        ));
        let report = result.unwrap();
        assert!(report.partial);
        assert!(report.observations[0].effective.is_none());
        assert!(lab.store.semantic_report(&id).unwrap().observations[0]
            .effective
            .is_none());
    }
}

#[test]
fn pending_reservation_survives_restart_without_resending() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("p3.db");
    let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let two = Scripted::new("two", true, Script::Unavailable);
    let id = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let (project, inputs) = pair_inputs(&lab, 0);
        let policy = policy(&one.descriptor);
        let id = start(&lab, &project, &inputs, &one, &two, &policy);
        let work = lab
            .store
            .reserve_semantic_work(&id, &Stage::One, &one.descriptor)
            .unwrap()
            .unwrap();
        assert!(!work.request.id.is_empty());
        assert!(lab
            .store
            .reserve_semantic_work(&id, &Stage::One, &one.descriptor)
            .unwrap()
            .is_none());
        id
    };
    let store = CaptureStore::open(&path).unwrap();
    let report = run(execute(&store, &id, &one, &two, &AtomicBool::new(false))).unwrap();
    assert_eq!(one.calls.load(Ordering::Relaxed), 0);
    assert!(report.partial);
    assert!(report.budget_charged_microusd > 0);
}

#[test]
fn candidate_handoff_rejects_stale_membership_cross_project_and_invalid_claim_ids() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let focus = &inputs[0].a.snapshot.key.object.0;
    let discovery = lab
        .store
        .discover_graph_candidates(
            &project,
            focus,
            &Default::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
    // Validate a fabricated reference while both projections are still current.
    let mut fabricated = lab
        .store
        .discover_graph_candidates(
            &project,
            focus,
            &Default::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert!(!fabricated.candidates.is_empty());
    for candidate in &mut fabricated.candidates {
        candidate.pair.other.claim = Some("fabricated".into());
    }
    assert!(lab
        .store
        .classification_inputs(&fabricated, "test-policy.1")
        .is_err());
    let other = lab.store.create_project("Other").unwrap();
    lab.store.move_knowledge_object(focus, &other.id).unwrap();
    lab.store.move_knowledge_object(focus, &project).unwrap();
    assert!(lab
        .store
        .classification_inputs(&discovery, "test-policy.1")
        .is_err());
    let mut invalid = inputs[0].clone();
    invalid.b.snapshot.key.project.0 = other.id.clone();
    assert!(invalid.validate().is_err());
}

#[test]
fn s2_missing_evidence_remains_unresolved_and_cancellation_is_durable() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let mut uncertain = answer(
        &inputs[0],
        Label::Relation {
            kind: RelationKind::Duplicates,
            direction: Direction::Symmetric,
        },
    );
    uncertain.evidence.clear();
    let descriptor = descriptor("two", true, ExecutionMode::Local);
    let semantic = uncertain.semantic(&inputs[0], &descriptor).unwrap();
    let mut observation = Observation {
        input: inputs[0].clone(),
        one: None,
        two: Some(semantic),
        effective: None,
        route: None,
        failure: None,
        awaiting_verification: false,
    };
    observation.decide();
    assert!(!observation.awaiting_verification);
    let stop = AtomicBool::new(false);
    let interrupt = || stop.store(true, Ordering::Relaxed);
    let mut one = Scripted::new("one", false, Script::Pending);
    one.during = Some(&interrupt);
    let two = Scripted::new("two", true, Script::Unavailable);
    let policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    let report = run(execute(&lab.store, &id, &one, &two, &stop)).unwrap();
    assert!(report.partial);
    assert!(report.accounting[0].estimated);
    assert_eq!(report.accounting[0].failure, Some(Failure::Cancelled));
    assert!(lab
        .store
        .reserve_semantic_work(&id, &Stage::One, &one.descriptor)
        .unwrap()
        .is_none());
}

#[test]
fn schema_parser_rejects_extra_fields_bad_types_wrong_directions_and_duplicate_ids() {
    let lab = Lab::new();
    let (_, inputs) = pair_inputs(&lab, 0);
    let descriptor = descriptor("one", false, ExecutionMode::Local);
    let a = answer(
        &inputs[0],
        Label::Relation {
            kind: RelationKind::Duplicates,
            direction: Direction::Symmetric,
        },
    );
    let envelope = serde_json::json!({"answers":[a]});
    let mut extra = envelope.clone();
    extra["answers"][0]["chain_of_thought"] = serde_json::json!("ignored");
    assert!(parse(&serde_json::to_vec(&extra).unwrap(), &inputs, &descriptor).is_err());
    for bad in ["related_to", "unknown"] {
        let mut changed = envelope.clone();
        changed["answers"][0]["kind"] = serde_json::json!(bad);
        assert!(parse(&serde_json::to_vec(&changed).unwrap(), &inputs, &descriptor).is_err());
    }
    let mut reversed = envelope.clone();
    reversed["answers"][0]["direction"] = serde_json::json!("a_to_b");
    assert!(parse(
        &serde_json::to_vec(&reversed).unwrap(),
        &inputs,
        &descriptor
    )
    .unwrap()[&inputs[0].pair.id]
        .is_err());
    let duplicate = serde_json::json!({"answers":[envelope["answers"][0],envelope["answers"][0]]});
    assert!(parse(
        &serde_json::to_vec(&duplicate).unwrap(),
        &inputs,
        &descriptor
    )
    .is_err());
}

#[test]
fn semantic_reservation_fault_rolls_back_budget_and_no_private_prompts_are_in_the_ledger() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let two = Scripted::new("two", true, Script::Label(Label::NO_RELATION));
    let policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    lab.store.execute_sql_for_test("CREATE TEMP TRIGGER p3_fail BEFORE INSERT ON cg2_semantic_attempts BEGIN SELECT RAISE(ABORT,'fixture rollback'); END;");
    assert!(lab
        .store
        .reserve_semantic_work(&id, &Stage::One, &one.descriptor)
        .is_err());
    assert_eq!(lab.store.semantic_report(&id).unwrap().requests, 0);
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM cg2_semantic_requests"),
        0
    );
    lab.store.execute_sql_for_test("DROP TRIGGER p3_fail");
    let before = lab
        .store
        .query_i64_for_test("SELECT count(*) FROM sync_bundles");
    run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(
        lab.store
            .query_i64_for_test("SELECT count(*) FROM sync_bundles"),
        before
    );
    let connections = lab.store.connection.lock().unwrap();
    let bad:bool=connections.query_row("SELECT EXISTS(SELECT 1 FROM sync_bundles WHERE instr(CAST(canonical_bytes AS TEXT),'cg2.semantic-prompt')>0)",[],|row|row.get(0)).unwrap();
    assert!(!bad);
}

#[test]
fn p3_scripted_train_and_development_benchmarks() {
    use crate::graph_v2::benchmark::{
        self, Mode, Prediction, Run, RunMetadata, StageVersion, Track,
    };
    for bytes in [TRAIN, DEV] {
        let corpus = load_corpus(bytes).unwrap();
        let mut one_predictions = BTreeMap::new();
        let mut combined_predictions = BTreeMap::new();
        let mut two_predictions = BTreeMap::new();
        let mut observations = Vec::new();
        let mut total_cost = 0;
        let mut calls = 0;
        for checkpoint in corpus.projects.iter().flat_map(|p| &p.checkpoints) {
            let lab = Lab::new();
            let identity = OPTIONS[0].identity("2026-11-18T00:00:00Z".into());
            let project = lab
                .store
                .create_graph_project("Benchmark", &identity, false)
                .unwrap();
            let objects: BTreeMap<_, _> = checkpoint
                .objects
                .iter()
                .map(|object| {
                    (
                        &object.snapshot.key.object,
                        store_seed(&lab, &project.id, object),
                    )
                })
                .collect();
            let mut native_claims = BTreeMap::new();
            for object in &checkpoint.objects {
                let projection = lab
                    .store
                    .current_graph_claims(&project.id, &objects[&object.snapshot.key.object])
                    .unwrap()
                    .unwrap();
                for (original, native) in object
                    .extraction
                    .claims
                    .iter()
                    .zip(projection.extraction.claims)
                {
                    native_claims.insert(
                        original.id.clone(),
                        (objects[&object.snapshot.key.object].clone(), native.id.0),
                    );
                }
            }
            for gold in &checkpoint.pairs {
                let (a, ac) = &native_claims[&gold.pair.a];
                let (b, bc) = &native_claims[&gold.pair.b];
                let discovery = lab
                    .store
                    .discover_graph_candidates(
                        &project.id,
                        a,
                        &Default::default(),
                        &AtomicBool::new(false),
                    )
                    .unwrap();
                let inputs = lab
                    .store
                    .classification_inputs(&discovery, "test-policy.1")
                    .unwrap()
                    .into_iter()
                    .filter(|i| {
                        i.a.claim.id.0 == *ac
                            && i.b.claim.id.0 == *bc
                            && i.b.snapshot.key.object.0 == *b
                    })
                    .collect::<Vec<_>>();
                assert_eq!(inputs.len(), 1);
                let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
                let two = Scripted::new("two", true, Script::Label(gold.gold));
                let policy = policy(&one.descriptor);
                let id = lab
                    .store
                    .begin_semantic_run(
                        &gold.pair.id,
                        &project.id,
                        &inputs,
                        inputs[0].coverage.clone(),
                        &policy,
                        &one.descriptor,
                        &two.descriptor,
                    )
                    .unwrap();
                let report = run(execute(
                    &lab.store,
                    &id,
                    &one,
                    &two,
                    &AtomicBool::new(false),
                ))
                .unwrap();
                let o = report.observations.into_iter().next().unwrap();
                let prediction =
                    |s: &Option<Semantic>| match s.as_ref().map(|s| s.judgement.verdict) {
                        Some(Verdict::Classified(label)) => Prediction::Label(label),
                        _ => Prediction::Abstain,
                    };
                one_predictions.insert(gold.pair.id.clone(), prediction(&o.one));
                two_predictions.insert(gold.pair.id.clone(), prediction(&o.two));
                combined_predictions.insert(gold.pair.id.clone(), prediction(&o.effective));
                observations.push(o);
                calls += report.requests;
                total_cost += report.budget_charged_microusd;
            }
        }
        let metadata = RunMetadata {
            run_id: "scripted-p3".into(),
            repository_revision: "b2e54ca418f4d3894cd1813a212d4b3ed8f546f9".into(),
            corpus_version: corpus.version.clone(),
            corpus_sha256: benchmark::digest(bytes),
            mode: Mode::Scripted,
            track: Track::V2Seven,
            seed: 19,
            stages: BTreeMap::from([(
                "fixture".into(),
                StageVersion {
                    provider: "fixture".into(),
                    model: "fixed-gold".into(),
                    model_revision: Some("1".into()),
                    prompt_sha256: fingerprint(&system_prompt(&Stage::Two)),
                    config_sha256: fingerprint(&policy(&descriptor(
                        "one",
                        false,
                        ExecutionMode::Local,
                    ))),
                },
            )]),
        };
        let make = |predictions| Run {
            schema: "cg2.run.1".into(),
            metadata: serde_json::from_value(serde_json::to_value(&metadata).unwrap()).unwrap(),
            claim_ranks: None,
            object_ranks: None,
            classifications: Some(predictions),
            extractions: None,
            verified: None,
            cutoffs: vec![],
            total_cost_microusd: Some(0),
        };
        let one = make(one_predictions);
        let two = make(two_predictions);
        let combined = make(combined_predictions);
        let scored = serde_json::to_value(benchmark::score(bytes, &combined).unwrap()).unwrap();
        assert_eq!(scored["classification"]["result"]["strict_accuracy"], 1.0);
        let routes: BTreeMap<_, _> = observations
            .iter()
            .flat_map(|o| o.route.as_ref().into_iter().flat_map(|r| &r.reasons))
            .fold(BTreeMap::<String, usize>::new(), |mut counts, reason| {
                *counts.entry(format!("{reason:?}")).or_default() += 1;
                counts
            });
        println!(
            "CG2_P3 {}",
            serde_json::json!({
                "corpus":corpus.version,"sha256":benchmark::digest(bytes),"mode":"scripted","billable_usd":0,
                "synthetic_accounting_microusd":total_cost,"requests":calls,"observations":observations.len(),
                "cost_per_pair_usd":0,"cost_per_correct_usd":0,"failure_rate":0,"budget_exhaustion_rate":0,
                "escalations":observations.iter().filter(|o|o.two.is_some()).count(),"reasons":routes,
                "audit":audit_metrics(&observations),"s1":benchmark::score(bytes,&one).unwrap(),
                "s2":benchmark::score(bytes,&two).unwrap(),"combined":scored
            })
        );
    }
}

/// Explicitly opt-in, billable evaluation of public train/development fixtures.
/// Config and key paths are supplied by the operator, never discovered from env secrets.
#[test]
#[ignore = "requires explicit live authorization, reviewed model capabilities, credentials and budget"]
fn p3_live_evaluation() {
    use crate::graph_v2::benchmark::{
        self, Mode, Prediction, Run, RunMetadata, StageVersion, Track,
    };
    use crate::providers::{credentials::FileCredentialSource, graph_semantic::OpenAiSemantic};
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Config {
        authorized: bool,
        one: Descriptor,
        two: Descriptor,
        policy: Policy,
        key_file: std::path::PathBuf,
        output: std::path::PathBuf,
        repository_revision: String,
        database_dir: std::path::PathBuf,
    }
    let path = std::env::var_os("ARTHUR_P3_LIVE_CONFIG")
        .expect("set ARTHUR_P3_LIVE_CONFIG to a reviewed JSON file");
    let config: Config = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(config.authorized && config.policy.valid() && config.policy.max_cost_microusd > 0);
    assert!(config.one.revision.is_some() && config.two.revision.is_some());
    assert_ne!(config.one.model, config.two.model);
    assert!(config.two.reasoning);
    assert!(config.one.mode == ExecutionMode::Cloud && config.two.mode == ExecutionMode::Cloud);
    assert!(
        !config.output.exists(),
        "use a new output path for each authorized invocation"
    );
    assert!(
        !config.database_dir.exists(),
        "use a new durable ledger directory for this authorized invocation"
    );
    std::fs::create_dir_all(&config.database_dir).unwrap();
    struct Accepted<'a> {
        inner: &'a OpenAiSemantic,
        receipts: std::sync::Mutex<Vec<serde_json::Value>>,
    }
    impl Provider for Accepted<'_> {
        fn descriptor(&self) -> &Descriptor {
            self.inner.descriptor()
        }
        fn classify<'a>(
            &'a self,
            request: &'a Request,
        ) -> crate::async_util::BoxFuture<'a, std::result::Result<Completion, ProviderFailure>>
        {
            Box::pin(async move {
                let completion = self.inner.classify(request).await?;
                if let Ok(receipt) = self.inner.acceptance_receipt(request, &completion) {
                    let mut receipts = self.receipts.lock().unwrap();
                    let receipt = serde_json::to_value(receipt).unwrap();
                    if !receipts.contains(&receipt) {
                        receipts.push(receipt);
                    }
                }
                Ok(completion)
            })
        }
    }
    let credentials = std::sync::Arc::new(FileCredentialSource::new(config.key_file));
    let one = OpenAiSemantic::evaluation(config.one.clone(), credentials.clone()).unwrap();
    let two = OpenAiSemantic::evaluation(config.two.clone(), credentials).unwrap();
    let one = Accepted {
        inner: &one,
        receipts: std::sync::Mutex::new(Vec::new()),
    };
    let two = Accepted {
        inner: &two,
        receipts: std::sync::Mutex::new(Vec::new()),
    };
    let mut remaining = config.policy.max_cost_microusd;
    let mut remaining_tokens = config.policy.max_tokens;
    let mut remaining_requests = config.policy.max_requests;
    let mut reports = Vec::new();
    // Held-out evaluation data is deliberately absent from this harness.
    for bytes in [TRAIN, DEV] {
        let corpus = load_corpus(bytes).unwrap();
        let mut first = BTreeMap::new();
        let mut second = BTreeMap::new();
        let mut combined = BTreeMap::new();
        let mut observations = Vec::new();
        let mut cost = 0;
        let mut requests = 0;
        let mut failures = 0;
        let mut costs_estimated = false;
        for (checkpoint_index, checkpoint) in corpus
            .projects
            .iter()
            .flat_map(|p| &p.checkpoints)
            .enumerate()
        {
            let lab = Lab {
                store: CaptureStore::open(
                    &config
                        .database_dir
                        .join(format!("{}-{checkpoint_index}.db", corpus.version)),
                )
                .unwrap(),
            };
            let project = lab
                .store
                .create_graph_project(
                    "Public P3 evaluation",
                    &OPTIONS[0].identity("2026-11-18T00:00:00Z".into()),
                    false,
                )
                .unwrap();
            let objects: BTreeMap<_, _> = checkpoint
                .objects
                .iter()
                .map(|o| (&o.snapshot.key.object, store_seed(&lab, &project.id, o)))
                .collect();
            let mut native = BTreeMap::new();
            for object in &checkpoint.objects {
                let p = lab
                    .store
                    .current_graph_claims(&project.id, &objects[&object.snapshot.key.object])
                    .unwrap()
                    .unwrap();
                for (original, claim) in object.extraction.claims.iter().zip(p.extraction.claims) {
                    native.insert(
                        original.id.clone(),
                        (objects[&object.snapshot.key.object].clone(), claim.id.0),
                    );
                }
            }
            for gold in &checkpoint.pairs {
                let (a, ac) = &native[&gold.pair.a];
                let (b, bc) = &native[&gold.pair.b];
                let discovery = lab
                    .store
                    .discover_graph_candidates(
                        &project.id,
                        a,
                        &Default::default(),
                        &AtomicBool::new(false),
                    )
                    .unwrap();
                let inputs = lab
                    .store
                    .classification_inputs(&discovery, &config.policy.version)
                    .unwrap()
                    .into_iter()
                    .filter(|i| {
                        i.a.claim.id.0 == *ac
                            && i.b.claim.id.0 == *bc
                            && i.b.snapshot.key.object.0 == *b
                    })
                    .collect::<Vec<_>>();
                assert_eq!(inputs.len(), 1);
                lab.store
                    .set_semantic_permission(&project.id, &config.one.provider, &Stage::One, true)
                    .unwrap();
                lab.store
                    .set_semantic_permission(&project.id, &config.two.provider, &Stage::Two, true)
                    .unwrap();
                let mut policy = config.policy.clone();
                policy.max_cost_microusd = remaining;
                policy.max_tokens = remaining_tokens;
                policy.max_requests = remaining_requests;
                let id = lab
                    .store
                    .begin_semantic_run(
                        &gold.pair.id,
                        &project.id,
                        &inputs,
                        inputs[0].coverage.clone(),
                        &policy,
                        &config.one,
                        &config.two,
                    )
                    .unwrap();
                let report = run(execute(
                    &lab.store,
                    &id,
                    &one,
                    &two,
                    &AtomicBool::new(false),
                ))
                .unwrap();
                remaining = remaining.saturating_sub(report.budget_charged_microusd);
                remaining_tokens = remaining_tokens.saturating_sub(report.reserved_tokens);
                remaining_requests = remaining_requests.saturating_sub(report.requests);
                cost += report.budget_charged_microusd;
                requests += report.requests;
                costs_estimated |= report.accounting.iter().any(|a| a.estimated);
                let overrun = report
                    .accounting
                    .iter()
                    .any(|a| a.failure == Some(Failure::CostOverrun));
                let o = report.observations.into_iter().next().unwrap();
                failures += usize::from(o.failure.is_some() || o.effective.is_none());
                let prediction =
                    |s: &Option<Semantic>| match s.as_ref().map(|s| s.judgement.verdict) {
                        Some(Verdict::Classified(label)) => Prediction::Label(label),
                        _ => Prediction::Abstain,
                    };
                first.insert(gold.pair.id.clone(), prediction(&o.one));
                second.insert(gold.pair.id.clone(), prediction(&o.two));
                combined.insert(gold.pair.id.clone(), prediction(&o.effective));
                observations.push(o);
                assert!(!overrun,"provider exceeded its price/usage bound: stop; inspect the durable runtime ledger");
            }
        }
        let stages = [("one", &config.one), ("two", &config.two)]
            .into_iter()
            .map(|(name, d)| {
                (
                    name.into(),
                    StageVersion {
                        provider: d.provider.clone(),
                        model: d.model.clone(),
                        model_revision: d.revision.clone(),
                        prompt_sha256: fingerprint(&system_prompt(&if name == "one" {
                            Stage::One
                        } else {
                            Stage::Two
                        })),
                        config_sha256: d.key(),
                    },
                )
            })
            .collect();
        let metadata = RunMetadata {
            run_id: "p3-live-explicit".into(),
            repository_revision: config.repository_revision.clone(),
            corpus_version: corpus.version.clone(),
            corpus_sha256: benchmark::digest(bytes),
            mode: Mode::Live,
            track: Track::V2Seven,
            seed: config.policy.seed,
            stages,
        };
        let make = |predictions| Run {
            schema: "cg2.run.1".into(),
            metadata: serde_json::from_value(serde_json::to_value(&metadata).unwrap()).unwrap(),
            claim_ranks: None,
            object_ranks: None,
            classifications: Some(predictions),
            extractions: None,
            verified: None,
            cutoffs: vec![],
            total_cost_microusd: Some(cost),
        };
        let combined_run = make(combined);
        let scored = serde_json::to_value(benchmark::score(bytes, &combined_run).unwrap()).unwrap();
        let correct = scored["classification"]["result"]["strict_accuracy"]
            .as_f64()
            .unwrap_or(0.0)
            * observations.len() as f64;
        let cost_per_correct = (correct > 0.0).then(|| cost as f64 / correct);
        reports.push(serde_json::json!({"corpus":corpus.version,"mode":"live","policy":config.policy,"requests":requests,"cost_microusd":cost,"cost_estimated":true,"usage_estimated":costs_estimated,"cost_per_pair_microusd":cost as f64/observations.len() as f64,"cost_per_correct_microusd":cost_per_correct,"one_capability_receipts":one.receipts.lock().unwrap().clone(),"two_capability_receipts":two.receipts.lock().unwrap().clone(),"failures":failures,"escalated":observations.iter().filter(|o|o.two.is_some()).count(),"audit":audit_metrics(&observations),"one":benchmark::score(bytes,&make(first)).unwrap(),"two_on_routed_pairs":benchmark::score(bytes,&make(second)).unwrap(),"combined":scored}));
        // Save each completed split even if a later split is interrupted.
        std::fs::write(&config.output, serde_json::to_vec_pretty(&reports).unwrap()).unwrap();
    }
}

#[test]
fn cost_contract_overrun_stops_both_stages_and_restart() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let one = Scripted::new("one", false, Script::HugeUsage);
    let two = Scripted::new("two", true, Script::Label(Label::NO_RELATION));
    let policy = policy(&one.descriptor);
    let id = start(&lab, &project, &inputs, &one, &two, &policy);
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(report.accounting[0].failure, Some(Failure::CostOverrun));
    assert!(report
        .observations
        .iter()
        .all(|o| o.one.is_none() && o.effective.is_none() && !o.awaiting_verification));
    assert!(report.partial);
    assert_eq!(report.budget_charged_microusd, 20);
    assert_eq!(two.calls.load(Ordering::Relaxed), 0);
    let again = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert_eq!(again.requests, 1);
}

#[test]
fn partial_batch_retains_valid_rows_and_unequal_audits_are_weighted() {
    use crate::graph_v2::decision::AuditSample;
    let lab = Lab::new();
    let (_, inputs) = pair_inputs(&lab, 0);
    let d = descriptor("two", true, ExecutionMode::Local);
    let positive = answer(
        &inputs[0],
        Label::Relation {
            kind: RelationKind::Duplicates,
            direction: Direction::Symmetric,
        },
    )
    .semantic(&inputs[0], &d)
    .unwrap();
    let negative = answer(&inputs[0], Label::NO_RELATION)
        .semantic(&inputs[0], &d)
        .unwrap();
    let mut other = inputs[0].clone();
    other.pair.id = "second-candidate".into();
    let parsed = parse(
        &serde_json::to_vec(
            &serde_json::json!({"answers":[answer(&inputs[0],Label::NO_RELATION)]}),
        )
        .unwrap(),
        &[inputs[0].clone(), other],
        &d,
    )
    .unwrap();
    assert!(parsed[&inputs[0].pair.id].is_ok());
    assert_eq!(
        parsed["second-candidate"].as_ref().err(),
        Some(&Failure::MissingCandidate)
    );
    let mut observations = Vec::new();
    for (ppm, sampled, relation) in [
        (1_000_000, true, true),
        (1_000_000, true, false),
        (500_000, true, true),
        (500_000, false, false),
    ] {
        let sample = AuditSample {
            run_id: "weight-fixture".into(),
            stratum: if ppm == 1_000_000 { "risk" } else { "routine" }.into(),
            inclusion_ppm: ppm,
            sampled,
        };
        observations.push(Observation {
            input: inputs[0].clone(),
            one: Some(negative.clone()),
            two: sampled.then(|| {
                if relation {
                    positive.clone()
                } else {
                    negative.clone()
                }
            }),
            effective: None,
            route: Some(Route {
                reasons: vec![],
                sample: Some(sample),
                stratum: "fixture".into(),
            }),
            failure: None,
            awaiting_verification: false,
        });
    }
    let measured = audit_metrics(&observations);
    assert_eq!(measured.raw_recovery_rate, Some(2.0 / 3.0));
    assert_eq!(measured.estimated_false_negative_fraction, Some(0.75));
    observations[0].two = None;
    assert!(audit_metrics(&observations)
        .estimated_false_negative_fraction
        .is_none());
}

#[test]
fn semantic_migration_fault_leaves_v14_unchanged() {
    use crate::storage::migrations;
    let mut c = Connection::open_in_memory().unwrap();
    migrations::migrate_with(&mut c, &migrations::STEPS[..14]).unwrap();
    assert!(migrations::migrate_with_fault_for_test(
        &mut c,
        &migrations::STEPS,
        15,
        migrations::MigrationFaultPoint::AfterVersionBump
    )
    .is_err());
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        14
    );
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'cg2_semantic_%'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    migrations::migrate_with(&mut c, &migrations::STEPS).unwrap();
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name LIKE 'cg2_semantic_%'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        5
    );
}

#[test]
fn unchanged_revision_id_cannot_authorize_altered_source_text_or_same_model_reasoner() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let two = Scripted::new("two", true, Script::Unavailable);
    let policy = policy(&one.descriptor);
    let mut altered = inputs.clone();
    altered[0]
        .a
        .snapshot
        .body
        .push_str("\nInvented source context");
    // Original anchors still match: authority must compare the whole snapshot.
    assert!(altered[0].validate().is_ok());
    assert!(lab
        .store
        .begin_semantic_run(
            "altered",
            &project,
            &altered,
            altered[0].coverage.clone(),
            &policy,
            &one.descriptor,
            &two.descriptor
        )
        .is_err());
    let mut same_model = one.descriptor.clone();
    same_model.reasoning = true;
    assert!(lab
        .store
        .begin_semantic_run(
            "same-model",
            &project,
            &inputs,
            inputs[0].coverage.clone(),
            &policy,
            &one.descriptor,
            &same_model
        )
        .is_err());
    assert_eq!(one.calls.load(Ordering::Relaxed), 0);
}

#[test]
fn legacy_negative_sampling_invokes_s2() {
    exercise_drex_negative_routing("test-policy.1", true);
}

#[test]
fn confidence_first_negative_sampling_stays_out_of_s2() {
    exercise_drex_negative_routing(
        crate::graph_v2::classification::CONFIDENCE_FIRST_ROUTING,
        false,
    );
}

fn exercise_drex_negative_routing(version: &str, audit_in_s2: bool) {
    use crate::graph_v2::drex_calibration::{self, DrexCalibration, Validation};

    let lab = Lab::new();
    let (project, mut inputs) = pair_inputs(&lab, 0);
    inputs.truncate(1);
    inputs[0].policy_version = version.into();
    let input = &inputs[0];
    let mut one = Scripted::new("fixture-one", false, Script::Label(Label::NO_RELATION));
    one.descriptor = crate::providers::graph_drex::descriptor();
    let two = Scripted::new("fixture-two", true, Script::Label(Label::NO_RELATION));
    lab.store
        .set_semantic_permission(&project, "drex", &Stage::One, true)
        .unwrap();
    let mut policy = policy(one.descriptor());
    policy.version = version.into();
    policy.calibration = None;
    policy.audit_ppm.insert("routine".into(), 500_000);
    policy.max_cost_microusd = 30_000;

    let receipt = DrexCalibration {
        version: drex_calibration::VERSION.into(),
        descriptor: one.descriptor().key(),
        operation: drex_calibration::binding().into(),
        policy: drex_calibration::policy_key(&policy),
        fit_sha256: fingerprint(&"synthetic fit samples"),
        validation_sha256: fingerprint(&"synthetic validation samples"),
        fit_review_sha256: fingerprint(&"synthetic fit review"),
        validation_review_sha256: fingerprint(&"synthetic validation review"),
        minimum_confidence: Some(0.8),
        positives: Default::default(),
        fit_eligible: drex_calibration::MIN_FIT,
        validation: drex_calibration::LANGUAGES
            .into_iter()
            .map(|language| {
                (
                    language.into(),
                    Validation {
                        eligible: drex_calibration::MIN_VALIDATION_PER_LANGUAGE,
                        errors: 0,
                    },
                )
            })
            .collect(),
    };
    drex_calibration::install(&mut policy, one.descriptor(), receipt).unwrap();
    let semantic = answer(input, Label::NO_RELATION)
        .semantic(input, one.descriptor())
        .unwrap();

    if !audit_in_s2 {
        let mut low = semantic.clone();
        low.judgement.confidence.self_reported = Some(0.79);
        assert_eq!(
            route("fixture", input, &low, one.descriptor(), &policy).reasons,
            vec![EscalationReason::LowConfidence]
        );

        let mut uncertain = answer(input, Label::NO_RELATION);
        uncertain.outcome = Outcome::Uncertain;
        uncertain.reason = Reason::AmbiguousDirection;
        let uncertain = uncertain.semantic(input, one.descriptor()).unwrap();
        assert!(
            !route("fixture", input, &uncertain, one.descriptor(), &policy)
                .reasons
                .is_empty()
        );

        let mut annotated = semantic.clone();
        annotated.judgement.uncertainties = vec![
            EscalationReason::ComplexConditions,
            EscalationReason::ScopeOrTime,
            EscalationReason::HighConsequence,
        ];
        assert!(
            route("fixture", input, &annotated, one.descriptor(), &policy)
                .reasons
                .is_empty()
        );
    }

    for audit in [false, true] {
        let logical_id = (0..128)
            .map(|i| format!("fixture-{i}"))
            .find(|logical_id| {
                route(logical_id, input, &semantic, one.descriptor(), &policy)
                    .sample
                    .is_some_and(|sample| sample.sampled == audit)
            })
            .expect("synthetic run ID with the required audit sample");
        let run_id = lab
            .store
            .begin_semantic_run(
                &logical_id,
                &project,
                &inputs,
                input.coverage.clone(),
                &policy,
                one.descriptor(),
                two.descriptor(),
            )
            .unwrap();
        let result = run(crate::graph_v2_classification_runtime::execute(
            &lab.store,
            &run_id,
            &one,
            &two,
            &AtomicBool::new(false),
        ))
        .unwrap();
        let observation = &result.observations[0];
        assert_eq!(observation.two.is_some(), audit && audit_in_s2);
        assert_eq!(
            lab.store.pending_negative_audits(&run_id).unwrap().len(),
            usize::from(audit && !audit_in_s2)
        );
        assert_eq!(
            observation
                .route
                .as_ref()
                .unwrap()
                .sample
                .as_ref()
                .unwrap()
                .sampled,
            audit
        );
        assert!(observation
            .one
            .as_ref()
            .unwrap()
            .judgement
            .confidence
            .calibrated
            .is_none());
        assert_eq!(observation.failure, None);
    }
    assert_eq!(two.calls.load(Ordering::Relaxed), usize::from(audit_in_s2));
}

#[test]
fn dispatch_splits_a_batch_that_exceeds_the_request_size_limit() {
    let lab = Lab::new();
    let (project, original) = pair_inputs(&lab, 0);
    let corpus = load_corpus(TRAIN).unwrap();
    store_seed(
        &lab,
        &project,
        &corpus.projects[0].checkpoints[0].objects[1],
    );
    let discovery = lab
        .store
        .discover_graph_candidates(
            &project,
            &original[0].a.snapshot.key.object.0,
            &Default::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
    let inputs = lab
        .store
        .classification_inputs(&discovery, "test-policy.1")
        .unwrap();
    assert_eq!(inputs.len(), 2);
    let mut one = Scripted::new("one", false, Script::Label(Label::NO_RELATION));
    let two = Scripted::new("two", true, Script::Label(Label::NO_RELATION));
    let size = |inputs: &[Input]| {
        request_size(&Request {
            id: "0".repeat(64),
            stage: Stage::One,
            inputs: inputs.to_vec(),
            prior: vec![None; inputs.len()],
            reasons: vec![vec![EscalationReason::MissingEvidence]; inputs.len()],
        })
        .unwrap()
    };
    one.descriptor.max_input_bytes = inputs
        .iter()
        .map(|input| size(std::slice::from_ref(input)))
        .max()
        .unwrap();
    assert!(size(&inputs[..2]) > one.descriptor.max_input_bytes);
    let id = start(
        &lab,
        &project,
        &inputs,
        &one,
        &two,
        &policy(&one.descriptor),
    );
    let report = run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert!(report.observations.iter().all(|o| o.one.is_some()));
    assert_eq!(one.calls.load(Ordering::Relaxed), inputs.len());
}
