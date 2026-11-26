use super::*;
use crate::graph_v2::{
    benchmark,
    classification::{Completion, Input, ProviderFailure},
};
use crate::graph_v2_classification_runtime::execute;
use crate::recall::testing::{run, Lab};
use crate::storage::graph_v2_classification::tests::{
    descriptor, pair_inputs, policy, store_seed, Script, Scripted,
};
use std::sync::atomic::AtomicUsize;

fn direction(k: RelationKind) -> Direction {
    if k.symmetric() {
        Direction::Symmetric
    } else {
        Direction::AToB
    }
}
fn positive(k: RelationKind) -> Label {
    Label::Relation {
        kind: k,
        direction: direction(k),
    }
}

fn classify(
    lab: &Lab,
    project: &str,
    inputs: &[Input],
    id: &str,
    one: Label,
    two: Script,
    max_requests: u32,
) -> String {
    use crate::graph_v2::classification::Provider;
    let one = Scripted::new("one", false, Script::Label(one));
    let two = Scripted::new("two", true, two);
    let mut policy = policy(one.descriptor());
    policy.calibration = None; // Every fixture case exercises independent S2.
    policy.max_requests = max_requests;
    let id = lab
        .store
        .begin_semantic_run(
            id,
            project,
            inputs,
            inputs[0].coverage.clone(),
            &policy,
            one.descriptor(),
            two.descriptor(),
        )
        .unwrap();
    run(execute(
        &lab.store,
        &id,
        &one,
        &two,
        &AtomicBool::new(false),
    ))
    .unwrap();
    id
}
pub(in crate::storage) struct Judge<'a> {
    descriptor: Descriptor,
    answer: Reason,
    failure: Option<Failure>,
    calls: AtomicUsize,
    pub(in crate::storage) during: Option<&'a (dyn Fn() + Send + Sync)>,
}
impl Judge<'_> {
    pub(in crate::storage) fn new(answer: Reason) -> Self {
        let mut descriptor = descriptor("independent-verifier", true, ExecutionMode::Local);
        descriptor.revision = Some("verifier.1".into());
        Self {
            descriptor,
            answer,
            failure: None,
            calls: AtomicUsize::new(0),
            during: None,
        }
    }
}
impl Verifier for Judge<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn qualified_for(&self, policy: &str) -> bool {
        policy == POLICY
    }
    fn assess<'a>(&'a self, request: &'a Request) -> VerificationFuture<'a> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(during) = self.during {
                during();
            }
            if let Some(reason) = self.failure {
                return Err(ProviderFailure {
                    reason,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            let (kind, direction, mut evidence) = proposal(&request.observation).unwrap();
            assert_eq!(request.rubric, rubric(kind));
            if let Some((side_a, required)) = required_role(kind, direction) {
                let input = &request.observation.input;
                let claim = if side_a {
                    &input.a.claim.id
                } else {
                    &input.b.claim.id
                };
                for item in &mut evidence {
                    if &item.claim == claim
                        && item.role == crate::graph_v2::decision::EvidenceRole::Assertion
                    {
                        item.role = required;
                    }
                }
            }
            if self.answer == Reason::InvalidEvidence {
                evidence[0].span.end_utf8 += 100_000;
            }
            let (predicate, applicability, primary) = match self.answer {
                Reason::PredicateFailed => {
                    (Finding::Failed, Finding::Satisfied, Finding::Satisfied)
                }
                Reason::ApplicabilityMismatch => {
                    (Finding::Satisfied, Finding::Failed, Finding::Satisfied)
                }
                Reason::AmbiguousPrimary => {
                    (Finding::Satisfied, Finding::Satisfied, Finding::Uncertain)
                }
                Reason::InsufficientEvidence => {
                    (Finding::Uncertain, Finding::Satisfied, Finding::Satisfied)
                }
                _ => (Finding::Satisfied, Finding::Satisfied, Finding::Satisfied),
            };
            let answer = Assessment {
                reading: None,
                attempt: request.attempt.clone(),
                kind,
                direction,
                predicate,
                applicability,
                primary,
                independent: Some(Label::Relation { kind, direction }),
                roles: Some(RoleAssessment::for_relation(kind, direction)),
                proof: Some(crate::graph_v2::semantic_contract::SemanticProof::fixture(
                    &request.observation.input,
                    kind,
                    direction,
                    &evidence,
                )),
                evidence,
                reason: if self.answer == Reason::InvalidEvidence {
                    Reason::Grounded
                } else {
                    self.answer
                },
            };
            Ok(Completion {
                bytes: serde_json::to_vec(&answer).unwrap(),
                reported_model: "verifier.1".into(),
                input_tokens: Some(20),
                output_tokens: Some(8),
            })
        })
    }
}
fn verify(lab: &Lab, id: &str, input: &Input, judge: Option<&dyn Verifier>) -> Outcome {
    run(lab
        .store
        .verify_relation(id, &input.pair.id, judge, &AtomicBool::new(false)))
    .unwrap()
}

#[test]
fn s2_is_authoritative_and_needs_independent_verification() {
    for (a, b) in [
        (
            positive(RelationKind::DependsOn),
            positive(RelationKind::Supports),
        ),
        (Label::NO_RELATION, positive(RelationKind::Duplicates)),
        (positive(RelationKind::Duplicates), Label::NO_RELATION),
        (positive(RelationKind::DependsOn), Label::NO_RELATION),
    ] {
        let lab = Lab::new();
        let (project, inputs) = pair_inputs(&lab, 2);
        let id = classify(&lab, &project, &inputs, "override", a, Script::Label(b), 16);
        let judge = Judge::new(Reason::Grounded);
        let result = verify(&lab, &id, &inputs[0], Some(&judge));
        assert!(result.partial);
        if let Label::Relation { kind, .. } = b {
            assert_eq!(result.status, Status::Verified);
            assert_eq!(result.edge.as_ref().unwrap().kind, kind);
            let again = verify(&lab, &id, &inputs[0], Some(&judge)).edge.unwrap();
            assert_eq!(again.version, 1);
            assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
        } else {
            let (reason, status) = if a == positive(RelationKind::DependsOn) {
                (Reason::DependencyReviewRequired, Status::Deferred)
            } else {
                (Reason::NoRelation, Status::Rejected)
            };
            assert_eq!((result.reason, result.status), (reason, status));
            assert!(result.edge.is_none());
            assert_eq!(judge.calls.load(Ordering::SeqCst), 0);
        }
        assert!(lab.store.list_relations().unwrap().is_empty());
    }
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "failed-s2",
        positive(RelationKind::Duplicates),
        Script::Unavailable,
        16,
    );
    assert_eq!(
        verify(&lab, &id, &inputs[0], None).reason,
        Reason::PendingClassification
    );
}

#[test]
fn valid_spans_do_not_establish_predicate_or_applicability() {
    for (reason, status) in [
        (Reason::PredicateFailed, Status::Rejected),
        (Reason::ApplicabilityMismatch, Status::Rejected),
        (Reason::InvalidEvidence, Status::Deferred),
        (Reason::InsufficientEvidence, Status::Suggested),
        (Reason::AmbiguousPrimary, Status::Suggested),
    ] {
        let lab = Lab::new();
        let (project, inputs) = pair_inputs(&lab, 0);
        let k = positive(RelationKind::Supersedes);
        let id = classify(&lab, &project, &inputs, "negative", k, Script::Label(k), 16);
        let result = verify(&lab, &id, &inputs[0], Some(&Judge::new(reason)));
        assert_eq!(result.status, status);
        assert_eq!(
            result.reason,
            if reason == Reason::InvalidEvidence {
                Reason::InvalidSpan
            } else {
                reason
            }
        );
    }
}

#[test]
fn lifecycle_human_authority_and_stale_reads() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Duplicates);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "initial",
        label,
        Script::Label(label),
        16,
    );
    let edge = verify(
        &lab,
        &id,
        &inputs[0],
        Some(&Judge::new(Reason::InsufficientEvidence)),
    )
    .edge
    .unwrap();
    assert_eq!(edge.status, Status::Suggested);
    let refused = lab
        .store
        .review_claim_relation(&project, &edge.id, edge.version, Review::Reject)
        .unwrap();
    let id = classify(
        &lab,
        &project,
        &inputs,
        "new-run",
        label,
        Script::Label(label),
        16,
    );
    let judge = Judge::new(Reason::Grounded);
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).status,
        Status::Rejected
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 0);
    assert!(lab
        .store
        .review_claim_relation(&project, &edge.id, edge.version, Review::Confirm)
        .is_err());
    let confirmed = lab
        .store
        .review_claim_relation(&project, &edge.id, refused.version, Review::Confirm)
        .unwrap();
    assert_eq!(confirmed.origin, Origin::User);
    let corrected = lab
        .store
        .review_claim_relation(
            &project,
            &edge.id,
            confirmed.version,
            Review::Correct(RelationKind::Extends, Direction::BToA),
        )
        .unwrap();
    assert_eq!(corrected.endpoints().0, inputs[0].b.snapshot.key.object.0);
    let pending = lab
        .store
        .review_claim_relation(&project, &edge.id, corrected.version, Review::RequestReview)
        .unwrap();
    assert_eq!(pending.status, Status::ReviewRequired);
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge))
            .edge
            .unwrap()
            .version,
        pending.version
    );
    let other = lab.store.create_project("Separate project").unwrap();
    assert!(lab
        .store
        .claim_relation_history(&other.id, &edge.id)
        .unwrap()
        .is_empty());
    assert!(lab
        .store
        .review_claim_relation(&other.id, &edge.id, pending.version, Review::Reject)
        .is_err());
    lab.store
        .move_knowledge_object(&inputs[0].a.snapshot.key.object.0, &other.id)
        .unwrap();
    assert_eq!(
        lab.store
            .claim_relation_groups(&project, "", 20)
            .unwrap()
            .groups[0]
            .edges[0]
            .status,
        Status::Stale
    );
    let stale = lab
        .store
        .mark_claim_relation_stale(&project, &edge.id, pending.version)
        .unwrap();
    let ended = lab
        .store
        .review_claim_relation(&project, &edge.id, stale.version, Review::Supersede)
        .unwrap();
    assert_eq!(ended.status, Status::Superseded);
    assert_eq!(ended.origin, Origin::User);
    assert_eq!(
        lab.store
            .claim_relation_history(&project, &edge.id)
            .unwrap()
            .len(),
        7
    );
}

#[test]
fn cloud_permission_budget_and_concurrent_revocation() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Duplicates);
    let mut judge = Judge::new(Reason::Grounded);
    judge.descriptor.mode = ExecutionMode::Cloud;
    let id = classify(
        &lab,
        &project,
        &inputs,
        "consent",
        label,
        Script::Label(label),
        16,
    );
    for stage in [
        crate::graph_v2::classification::Stage::One,
        crate::graph_v2::classification::Stage::Two,
    ] {
        lab.store
            .set_semantic_permission(&project, "fixture", &stage, true)
            .unwrap();
    }
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).reason,
        Reason::Permission
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 0);
    lab.store
        .set_verifier_permission(&project, "fixture", true)
        .unwrap();
    let revoke = || {
        lab.store
            .set_verifier_permission(&project, "fixture", false)
            .unwrap()
    };
    judge.during = Some(&revoke);
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).reason,
        Reason::Permission
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "small-run",
        label,
        Script::Label(label),
        2,
    );
    lab.store
        .set_verifier_permission(&project, "fixture", true)
        .unwrap();
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).reason,
        Reason::Budget
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "money-cap",
        label,
        Script::Label(label),
        16,
    );
    judge.descriptor.input_microusd_per_million = 1_000_000_000;
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).reason,
        Reason::Budget
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn transaction_fault_leaves_reservation_and_reopen_never_resends() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("verify.sqlite");
    let judge = Judge::new(Reason::Grounded);
    let (id, inputs) = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let (project, inputs) = pair_inputs(&lab, 0);
        let label = positive(RelationKind::Duplicates);
        let id = classify(
            &lab,
            &project,
            &inputs,
            "fault",
            label,
            Script::Label(label),
            16,
        );
        let before = lab
            .store
            .query_i64_for_test("SELECT count(*) FROM sync_bundles");
        lab.store.connection.lock().unwrap().execute_batch("CREATE TEMP TRIGGER p4_fault BEFORE INSERT ON cg2_relation_history BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
        assert!(run(lab.store.verify_relation(
            &id,
            &inputs[0].pair.id,
            Some(&judge),
            &AtomicBool::new(false)
        ))
        .is_err());
        assert_eq!(
            lab.store
                .query_i64_for_test("SELECT count(*) FROM cg2_claim_relations"),
            0
        );
        assert_eq!(
            lab.store.query_i64_for_test(
                "SELECT count(*) FROM cg2_verification_attempts WHERE state='pending'"
            ),
            1
        );
        assert_eq!(
            lab.store
                .query_i64_for_test("SELECT count(*) FROM sync_bundles"),
            before
        );
        (id, inputs)
    };
    let lab = Lab {
        store: CaptureStore::open(&path).unwrap(),
    };
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).reason,
        Reason::UnknownAttempt
    );
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
    let mut alternative = Judge::new(Reason::Grounded);
    alternative.descriptor.model = "another-independent-verifier".into();
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&alternative)).reason,
        Reason::UnknownAttempt
    );
    assert_eq!(alternative.calls.load(Ordering::SeqCst), 0);
}

const TRAIN: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-train.json");
const DEV: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-development.json");

struct CheckpointFixture {
    lab: Lab,
    project: String,
    claims: BTreeMap<crate::graph_v2::claims::ClaimId, (String, crate::graph_v2::claims::ClaimId)>,
}
impl CheckpointFixture {
    fn new(step: &benchmark::Checkpoint) -> Self {
        let lab = Lab::new();
        let identity =
            crate::providers::graph_embedding::OPTIONS[0].identity("2026-11-18T00:00:00Z".into());
        let project = lab
            .store
            .create_graph_project("Verification corpus", &identity, false)
            .unwrap()
            .id;
        let mut claims = BTreeMap::new();
        for object in &step.objects {
            let id = store_seed(&lab, &project, object);
            let projection = lab
                .store
                .current_graph_claims(&project, &id)
                .unwrap()
                .unwrap();
            for (gold, native) in object
                .extraction
                .claims
                .iter()
                .zip(projection.extraction.claims)
            {
                claims.insert(gold.id.clone(), (id.clone(), native.id));
            }
        }
        Self {
            lab,
            project,
            claims,
        }
    }

    fn input(&self, gold: &benchmark::Annotation) -> Input {
        let (a, ac) = &self.claims[&gold.pair.a];
        let (b, bc) = &self.claims[&gold.pair.b];
        let discovery = self
            .lab
            .store
            .discover_graph_candidates(
                &self.project,
                a,
                &Default::default(),
                &AtomicBool::new(false),
            )
            .unwrap();
        self.lab
            .store
            .classification_inputs(&discovery, "test-policy.1")
            .unwrap()
            .into_iter()
            .find(|input| {
                input.a.claim.id == *ac
                    && input.b.claim.id == *bc
                    && input.b.snapshot.key.object.0 == *b
            })
            .unwrap()
    }
}

#[test]
fn native_multi_claim_aggregation_keeps_manual_v1_edge_and_distinct_primary_relations() {
    let corpus = benchmark::load_corpus(DEV).unwrap();
    let step = corpus
        .projects
        .iter()
        .flat_map(|p| &p.checkpoints)
        .find(|s| s.id == "dev-intake/initial")
        .unwrap();
    let fixture = CheckpointFixture::new(step);
    let a = fixture.input(&step.pairs[0]);
    let b = fixture.input(&step.pairs[1]);
    assert_eq!(a.a.snapshot.key.object, b.a.snapshot.key.object);
    assert_eq!(a.b.snapshot.key.object, b.b.snapshot.key.object);
    let legacy = fixture
        .lab
        .store
        .create_relation(
            crate::storage::relation_store::NewRelation {
                kind: "related_to".into(),
                source_object_id: a.a.snapshot.key.object.0.clone(),
                target_object_id: a.b.snapshot.key.object.0.clone(),
            },
            "user",
        )
        .unwrap();
    // Aggregation exercises publication and canonical identity; strict endpoint
    // evidence for contradictions is covered by the correctness regression suite.
    let positive_a = positive(RelationKind::Duplicates);
    let id = classify(
        &fixture.lab,
        &fixture.project,
        &[a.clone()],
        "multi-a",
        positive_a,
        Script::Label(positive_a),
        16,
    );
    let judge = Judge::new(Reason::Grounded);
    let first = verify(&fixture.lab, &id, &a, Some(&judge)).edge.unwrap();
    assert_eq!(first.endpoints(), objects(&first.observation));
    let reversed_discovery = fixture
        .lab
        .store
        .discover_graph_candidates(
            &fixture.project,
            &a.b.snapshot.key.object.0,
            &Default::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
    let reversed = fixture
        .lab
        .store
        .classification_inputs(&reversed_discovery, "test-policy.1")
        .unwrap()
        .into_iter()
        .find(|input| input.a.claim.id == a.b.claim.id && input.b.claim.id == a.a.claim.id)
        .unwrap();
    let reverse_run = classify(
        &fixture.lab,
        &fixture.project,
        &[reversed.clone()],
        "multi-reversed",
        positive_a,
        Script::Label(positive_a),
        16,
    );
    let normalized = verify(&fixture.lab, &reverse_run, &reversed, Some(&judge))
        .edge
        .unwrap();
    assert_eq!(normalized.id, first.id);
    assert_eq!(normalized.version, first.version);
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);

    let positive_b = positive(RelationKind::Extends);
    let id = classify(
        &fixture.lab,
        &fixture.project,
        &[b.clone()],
        "multi-b",
        positive_b,
        Script::Label(positive_b),
        16,
    );
    let second = verify(&fixture.lab, &id, &b, Some(&judge)).edge.unwrap();
    assert_ne!(first.id, second.id);
    let result = fixture
        .lab
        .store
        .claim_relation_groups(&fixture.project, "", 128)
        .unwrap();
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].edges.len(), 2);
    assert_eq!(fixture.lab.store.list_relations().unwrap()[0].id, legacy.id);
}

#[test]
fn suggested_can_upgrade_with_independent_assessment_and_failures_defer() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Duplicates);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "missing",
        label,
        Script::Label(label),
        16,
    );
    assert_eq!(
        verify(&lab, &id, &inputs[0], None).reason,
        Reason::ProviderUnavailable
    );
    let mut judge = Judge::new(Reason::Grounded);
    judge.failure = Some(Failure::Unavailable);
    for _ in 0..3 {
        assert_eq!(
            verify(&lab, &id, &inputs[0], Some(&judge)).status,
            Status::Deferred
        );
    }
    assert_eq!(judge.calls.load(Ordering::SeqCst), 2);
    let attempts = lab
        .store
        .verification_attempts(&project, &id, &inputs[0].pair.id)
        .unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[1].reservation.retry_number, 1);
    assert_eq!(
        attempts[0].usage.as_ref().unwrap().cost_basis,
        "reserved_unknown_usage"
    );
    assert!(lab
        .store
        .verification_attempts("another-project", &id, &inputs[0].pair.id)
        .unwrap()
        .is_empty());

    let id = classify(
        &lab,
        &project,
        &inputs,
        "suggest",
        label,
        Script::Label(label),
        16,
    );
    let suggested = verify(
        &lab,
        &id,
        &inputs[0],
        Some(&Judge::new(Reason::InsufficientEvidence)),
    )
    .edge
    .unwrap();
    assert_eq!(suggested.status, Status::Suggested);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "verified",
        label,
        Script::Label(label),
        16,
    );
    let verified = verify(&lab, &id, &inputs[0], Some(&Judge::new(Reason::Grounded)))
        .edge
        .unwrap();
    assert_eq!(verified.status, Status::Verified);
    assert_eq!(verified.id, suggested.id);
    assert_eq!(verified.version, suggested.version + 1);
}

#[test]
fn source_edit_during_verification_and_partial_claims_prevent_publication() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Duplicates);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "race",
        label,
        Script::Label(label),
        16,
    );
    let mut judge = Judge::new(Reason::Grounded);
    let edit = || {
        lab.store
            .update_object(
                &inputs[0].a.snapshot.key.object.0,
                crate::storage::lineage_store::Changes {
                    body: Some("A new source revision".into()),
                    ..Default::default()
                },
            )
            .unwrap();
    };
    judge.during = Some(&edit);
    assert_eq!(
        verify(&lab, &id, &inputs[0], Some(&judge)).status,
        Status::Stale
    );
    assert!(lab
        .store
        .claim_relation_groups(&project, "", 8)
        .unwrap()
        .groups
        .is_empty());
    let mut altered = inputs[0].clone();
    altered.b.extraction.status = crate::graph_v2::claims::ExtractionStatus::Partial;
    altered.b.publication = fingerprint(&altered.b.extraction);
    assert!(altered.validate().is_err());
}

#[test]
fn p4_scripted_corpus_benchmark() {
    use benchmark::{Mode, Prediction, Run, RunMetadata, StageVersion, Track};
    for bytes in [TRAIN, DEV] {
        let corpus = benchmark::load_corpus(bytes).unwrap();
        let mut verified = BTreeMap::new();
        let mut predictions = BTreeMap::new();
        let mut reasons = BTreeMap::<String, usize>::new();
        let mut requests = 0;
        for step in corpus.projects.iter().flat_map(|p| &p.checkpoints) {
            let fixture = CheckpointFixture::new(step);
            let mut edges = Vec::new();
            for gold in &step.pairs {
                let input = fixture.input(gold);
                let positive_gold = gold.gold != Label::NO_RELATION;
                // Deliberately overpropose every negative. The verifier is label-aware in this fixture.
                let proposed = if positive_gold {
                    gold.gold
                } else {
                    positive(RelationKind::Contradicts)
                };
                let id = classify(
                    &fixture.lab,
                    &fixture.project,
                    &[input.clone()],
                    &gold.pair.id,
                    Label::NO_RELATION,
                    Script::Label(proposed),
                    16,
                );
                let judge = Judge::new(if positive_gold {
                    Reason::Grounded
                } else {
                    match gold.pair.id.split('/').next().unwrap() {
                        "train-guards" | "train-reported" | "dev-versions" | "dev-contrast" => {
                            Reason::ApplicabilityMismatch
                        }
                        _ => Reason::PredicateFailed,
                    }
                });
                let outcome = verify(&fixture.lab, &id, &input, Some(&judge));
                requests += judge.calls.load(Ordering::SeqCst);
                *reasons
                    .entry(format!("{:?}/{:?}", outcome.status, outcome.reason))
                    .or_default() += 1;
                let edge = outcome.edge.unwrap();
                if edge.status == Status::Verified {
                    let stored = fixture
                        .lab
                        .store
                        .claim_relation_history(&fixture.project, &edge.id)
                        .unwrap()
                        .pop()
                        .unwrap();
                    assert_eq!(stored.status, Status::Verified);
                    let mut judgement = stored.observation.effective.unwrap().judgement;
                    judgement.candidate_id = gold.pair.id.clone();
                    judgement.a = gold.pair.a.clone();
                    judgement.b = gold.pair.b.clone();
                    judgement.a_revision = gold.pair.a_revision.clone();
                    judgement.b_revision = gold.pair.b_revision.clone();
                    judgement.evidence = stored
                        .evidence
                        .into_iter()
                        .map(|mut item| {
                            item.claim = if item.claim == input.a.claim.id {
                                gold.pair.a.clone()
                            } else {
                                gold.pair.b.clone()
                            };
                            item
                        })
                        .collect();
                    let Verdict::Classified(label) = judgement.verdict else {
                        panic!("verified fixture requires a relation");
                    };
                    predictions.insert(gold.pair.id.clone(), Prediction::Label(label));
                    edges.push(judgement);
                } else if edge.status == Status::Suggested {
                    assert!(positive_gold);
                    assert!(crate::graph_v2::proposition_contract::required(edge.kind));
                    assert_eq!(edge.reason, Reason::AmbiguousPrimary);
                    predictions.insert(gold.pair.id.clone(), Prediction::Abstain);
                } else {
                    assert_eq!(edge.status, Status::Rejected);
                    predictions.insert(gold.pair.id.clone(), Prediction::Label(Label::NO_RELATION));
                }
            }
            verified.insert(step.id.clone(), edges);
        }
        let run = Run {
            schema: "cg2.run.1".into(),
            metadata: RunMetadata {
                run_id: "p4-scripted".into(),
                repository_revision: "ea561817c859bbbd5013c33ea47e9117b2bfdb25".into(),
                corpus_version: corpus.version.clone(),
                corpus_sha256: benchmark::digest(bytes),
                mode: Mode::Scripted,
                track: Track::V2Seven,
                seed: 19,
                stages: BTreeMap::from([(
                    "evidence_verification".into(),
                    StageVersion {
                        provider: "fixture".into(),
                        model: "independent-verifier".into(),
                        model_revision: Some("verifier.1".into()),
                        prompt_sha256: fingerprint(&SYSTEM_INSTRUCTIONS),
                        config_sha256: fingerprint(&POLICY),
                    },
                )]),
            },
            claim_ranks: None,
            object_ranks: None,
            classifications: Some(predictions),
            extractions: None,
            verified: Some(verified),
            cutoffs: vec![],
            total_cost_microusd: Some(0),
        };
        let scored = serde_json::to_value(benchmark::score(bytes, &run).unwrap()).unwrap();
        println!(
            "CG2_P4 {}",
            serde_json::json!({"report":scored,"decisions":reasons,"verifier_requests":requests,
            "scripted_reported_input_tokens":requests*20,"scripted_reported_output_tokens":requests*8,"live_quality":"NOT_RUN"})
        );
        assert_eq!(scored["graph"]["result"]["verified_precision"], 1.0);
        // Old scripted proofs lack policy-11 endpoint evidence. These are
        // abstentions, not fabricated positive/negative answers or perfect recall.
        assert!(
            scored["graph"]["result"]["verified_recall"]
                .as_f64()
                .unwrap()
                < 1.0
        );
        assert_eq!(
            scored["classification"]["result"]["direction_accuracy"],
            1.0
        );
    }
}

#[test]
fn schema16_migration_rolls_back_history_and_ledger_together() {
    use crate::storage::migrations::*;
    let mut c = Connection::open_in_memory().unwrap();
    migrate_with(&mut c, &STEPS[..15]).unwrap();
    assert!(migrate_with_fault_for_test(
        &mut c,
        &STEPS[..16],
        16,
        MigrationFaultPoint::AfterVersionBump
    )
    .is_err());
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        15
    );
    assert_eq!(
        c.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='cg2_claim_relations'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    migrate_with(&mut c, &STEPS[..16]).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        16
    );
}

#[test]
fn strict_verifier_output_cannot_change_kind_direction_or_submit_reasoning() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Supports);
    let id = classify(
        &lab,
        &project,
        &inputs,
        "wire",
        label,
        Script::Label(label),
        16,
    );
    let judge = Judge::new(Reason::Grounded);
    let Admission::Work(work) = lab
        .store
        .admit(&id, &inputs[0].pair.id, Some(&judge))
        .unwrap()
    else {
        panic!("fixture must reserve");
    };
    let result = run(judge.assess(&work.request)).ok().unwrap();
    assert!(assess(&work.request, &result.bytes).is_ok());
    for (key, value) in [
        ("direction", serde_json::json!("b_to_a")),
        ("kind", serde_json::json!("derived_from")),
        ("attempt", serde_json::json!("wrong")),
        ("reasoning", serde_json::json!("hidden trace")),
    ] {
        let mut response: serde_json::Value = serde_json::from_slice(&result.bytes).unwrap();
        response[key] = value;
        let expected = if key == "reasoning" {
            Reason::InvalidSchema
        } else {
            Reason::InvalidResponse
        };
        assert_eq!(
            assess(&work.request, &serde_json::to_vec(&response).unwrap()).unwrap_err(),
            expected
        );
    }
    let mut response: Assessment = serde_json::from_slice(&result.bytes).unwrap();
    for item in &mut response.evidence {
        item.role = crate::graph_v2::decision::EvidenceRole::Assertion;
    }
    assert!(matches!(
        assess(&work.request, &serde_json::to_vec(&response).unwrap()),
        Err(Reason::CitationRoleMismatch)
    ));
}

#[test]
fn previous_model_policy_is_review_required_but_history_is_preserved() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let label = positive(RelationKind::Duplicates);
    let original_run = classify(
        &lab,
        &project,
        &inputs,
        "legacy",
        label,
        Script::Label(label),
        16,
    );
    let judge = Judge::new(Reason::Grounded);
    let mut legacy = verify(&lab, &original_run, &inputs[0], Some(&judge))
        .edge
        .unwrap();
    legacy.policy = "cg2.evidence.1".into();
    let current_version = legacy.version;
    lab.store
        .journaled_write(|writer| writer.domain(|c| persist(c, &mut legacy, Some(current_version))))
        .unwrap();

    let page = lab.store.claim_relation_groups(&project, "", 16).unwrap();
    assert_eq!(page.groups[0].edges[0].status, Status::ReviewRequired);
    assert_eq!(page.groups[0].edges[0].reason, Reason::PolicyChanged);
    let old_history = lab
        .store
        .claim_relation_history(&project, &legacy.id)
        .unwrap();
    assert_eq!(old_history.last().unwrap().status, Status::Verified);

    let new_run = classify(
        &lab,
        &project,
        &inputs,
        "fresh",
        label,
        Script::Label(label),
        16,
    );
    let fresh = verify(&lab, &new_run, &inputs[0], Some(&judge))
        .edge
        .unwrap();
    assert_eq!(fresh.status, Status::Verified);
    assert_eq!(fresh.policy, POLICY);
    assert_eq!(fresh.version, legacy.version + 1);
    assert_eq!(judge.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn verifier_protocol_errors_are_deferred_with_their_specific_reason() {
    for (name, failure, reason) in [
        ("syntax", Failure::InvalidJson, Reason::InvalidJson),
        ("schema", Failure::InvalidSchema, Reason::InvalidSchema),
        (
            "citations",
            Failure::InvalidCitation,
            Reason::InvalidCitation,
        ),
        (
            "wrong_role",
            Failure::CitationRoleMismatch,
            Reason::CitationRoleMismatch,
        ),
        (
            "wrong_source",
            Failure::CitationSourceMismatch,
            Reason::CitationSourceMismatch,
        ),
        ("invalid_span", Failure::InvalidSpan, Reason::InvalidSpan),
        (
            "missing_evidence",
            Failure::MissingEvidence,
            Reason::MissingEvidence,
        ),
        ("length", Failure::Truncated, Reason::Truncated),
        ("refusal", Failure::Refused, Reason::ProviderRefused),
        ("transport", Failure::UnknownAttempt, Reason::UnknownAttempt),
        (
            "assessment",
            Failure::InvalidAssessment,
            Reason::InvalidResponse,
        ),
    ] {
        let lab = Lab::new();
        let (project, inputs) = pair_inputs(&lab, 0);
        let label = positive(RelationKind::Duplicates);
        let id = classify(
            &lab,
            &project,
            &inputs,
            name,
            label,
            Script::Label(label),
            16,
        );
        let mut judge = Judge::new(Reason::Grounded);
        judge.failure = Some(failure);
        let result = verify(&lab, &id, &inputs[0], Some(&judge));
        assert_eq!((result.status, result.reason), (Status::Deferred, reason));
        let diagnostics = lab
            .store
            .verification_attempts(&project, &id, &inputs[0].pair.id)
            .unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].usage.as_ref().unwrap().failure,
            Some(failure)
        );
    }
}

#[test]
fn graph_shared_evolution_keeps_completed_diagnostic_policy_and_fences_stale_sources() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let input = inputs[0].clone();
    let label = positive(RelationKind::Contradicts);
    let run_id = classify(
        &lab,
        &project,
        std::slice::from_ref(&input),
        "retain-diagnostic",
        label,
        Script::Label(label),
        32,
    );
    let judge = Judge::new(Reason::Grounded);
    let mut edge = run(lab.store.verify_relation(
        &run_id,
        &input.pair.id,
        Some(&judge),
        &AtomicBool::new(false),
    ))
    .unwrap()
    .edge
    .unwrap();
    // Historical diagnostic material retains its own policy and publication
    // status; it must not be upgraded merely because a new worker sees it.
    let expected = edge.version;
    edge.status = Status::Suggested;
    edge.policy = "cg2.evidence.9.muse-diagnostic.1".into();
    lab.store
        .journaled_write(|w| w.domain(|c| persist(c, &mut edge, Some(expected))))
        .unwrap();
    let retained = lab
        .store
        .retained_evolution_assessment(&run_id, &input.pair.id, &|_| Ok(true))
        .unwrap()
        .unwrap();
    assert_eq!(retained.edge.as_ref().unwrap().version, edge.version);
    assert_eq!(retained.edge.as_ref().unwrap().policy, edge.policy);
    assert_eq!(retained.status, Status::Suggested);
    assert_eq!(judge.calls.load(Ordering::SeqCst), 1);
    assert!(lab
        .store
        .retained_evolution_assessment(&run_id, &input.pair.id, &|_| Ok(false))
        .is_err());
    lab.store
        .update_object(
            &input.a.snapshot.key.object.0,
            crate::storage::lineage_store::Changes {
                body: Some("A revised assertion.".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(lab
        .store
        .retained_evolution_assessment(&run_id, &input.pair.id, &|_| Ok(true))
        .unwrap()
        .is_none());
}

#[test]
fn graph_correctness_historical_independent_policy_keeps_its_trust_boundary() {
    let lab = Lab::new();
    let (project, inputs) = pair_inputs(&lab, 0);
    let input = &inputs[0];
    let label = positive(RelationKind::Duplicates);
    let id = classify(
        &lab,
        &project,
        std::slice::from_ref(input),
        "historical-trust",
        label,
        Script::Label(label),
        32,
    );
    let judge = Judge::new(Reason::Grounded);
    let mut edge = verify(&lab, &id, input, Some(&judge)).edge.unwrap();
    assert_eq!(edge.status, Status::Verified);
    edge.policy = "cg2.evidence.10".into();
    assert!(edge.trusted_verified());
    edge.policy = "cg2.evidence.10.muse-diagnostic.1".into();
    assert!(!edge.trusted_verified());
    edge.policy = crate::graph_v2::verification::MUSE_DIAGNOSTIC_POLICY.into();
    assert!(!edge.trusted_verified());
    edge.policy = "cg2.evidence.99".into();
    assert!(!edge.trusted_verified());
}
