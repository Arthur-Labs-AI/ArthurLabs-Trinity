use std::collections::{BTreeMap, BTreeSet};

use crate::graph_v2::benchmark::{
    digest, load_corpus, score, validate_splits, Mode, ObjectRank, Prediction, Run, RunMetadata,
    StageVersion, Track, RUN_SCHEMA,
};
use crate::graph_v2::claims::ExtractionStatus;
use crate::graph_v2::decision::{
    resolve, validate_evidence, AuditSample, CalibratedConfidence, Confidence, EscalationReason,
    Failure, Judgement, NegativeAudit, Pair, Resolution, SystemOne, SystemTwo, Verdict,
};
use crate::graph_v2::ontology::{Direction, Label, RelationKind};
use crate::graph_v2::ONTOLOGY_VERSION;

const DEV: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-development.json");
const TRAIN: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-train.json");
const EVAL: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-evaluation.json");

fn judgement(pair: &Pair, verdict: Verdict) -> Judgement {
    Judgement {
        ontology_version: ONTOLOGY_VERSION.into(),
        candidate_id: pair.id.clone(),
        a: pair.a.clone(),
        b: pair.b.clone(),
        a_revision: pair.a_revision.clone(),
        b_revision: pair.b_revision.clone(),
        provider: "fixture".into(),
        model: "fixed".into(),
        model_revision: Some("1".into()),
        prompt_version: "1".into(),
        verdict,
        confidence: Confidence {
            self_reported: Some(0.9),
            calibrated: None,
        },
        uncertainties: vec![],
        competing_kinds: BTreeSet::new(),
        evidence: vec![],
    }
}

#[test]
fn corpus_is_versioned_and_project_disjoint() {
    let corpora = [
        load_corpus(TRAIN).unwrap(),
        load_corpus(DEV).unwrap(),
        load_corpus(EVAL).unwrap(),
    ];
    validate_splits(&corpora).unwrap();
    assert!(validate_splits(&[load_corpus(TRAIN).unwrap(), load_corpus(TRAIN).unwrap()]).is_err());
    let labels: BTreeSet<_> = corpora[0]
        .projects
        .iter()
        .flat_map(|p| &p.checkpoints)
        .flat_map(|s| &s.pairs)
        .filter_map(|gold| match gold.gold {
            Label::Relation { kind, .. } => Some(kind),
            Label::NO_RELATION => None,
        })
        .collect();
    assert_eq!(labels, BTreeSet::from(RelationKind::ALL));
}

#[test]
fn conditional_time_scope_and_explicit_replacement_fixture_contract() {
    let corpus = load_corpus(DEV).unwrap();
    let steps = &corpus.projects[0].checkpoints;
    assert_eq!(
        steps[0].pairs[0].gold,
        Label::Relation {
            kind: RelationKind::Contradicts,
            direction: Direction::Symmetric
        }
    );
    assert_eq!(
        steps[1].pairs[0].gold,
        Label::Relation {
            kind: RelationKind::Supersedes,
            direction: Direction::BToA
        }
    );
    assert!(steps
        .iter()
        .all(|s| s.pairs[1..].iter().all(|p| p.gold == Label::NO_RELATION)));
    let corpus = load_corpus(TRAIN).unwrap();
    let guards = &corpus
        .projects
        .iter()
        .find(|p| p.id.0 == "train-guards")
        .unwrap()
        .checkpoints[0];
    assert_eq!(guards.pairs[0].gold, Label::NO_RELATION);
    assert_ne!(
        guards.objects[0].extraction.claims[0].conditions[0]
            .source
            .quote,
        guards.objects[1].extraction.claims[0].conditions[0]
            .source
            .quote
    );
}

#[test]
fn adaptive_fixtures_keep_context_conditions_quantifiers_and_question() {
    let corpus = load_corpus(DEV).unwrap();
    let objects = &corpus.projects[1].checkpoints[0].objects;
    assert_eq!(
        objects
            .iter()
            .map(|o| o.extraction.claims.len())
            .collect::<Vec<_>>(),
        [5, 1, 0]
    );
    let claims = &objects[0].extraction.claims;
    let field = &claims[0].context[0];
    assert_eq!(field.field, crate::graph_v2::claims::Field::Title);
    assert_eq!(field.quote, "Intake service");
    assert_eq!(
        claims[1].time.as_ref().unwrap().source.quote,
        "after seven days"
    );
    assert_eq!(claims[2].quantifiers[0].quote, "Не всички");
    assert_eq!(
        claims[2].polarity,
        crate::graph_v2::claims::Polarity::Negative
    );
    assert_eq!(claims[3].conditions.len(), 2);
    assert_eq!(
        claims[3].conditions[1].kind,
        crate::graph_v2::claims::ConditionKind::Unless
    );
    assert_eq!(
        claims[3].modality,
        crate::graph_v2::claims::Modality::Requirement
    );
    assert_eq!(claims[4].quantifiers[0].quote, "every");
}

#[test]
fn spans_reject_fabricated_bulgarian_offsets_wrong_revision_and_missing_qualifier_anchors() {
    let corpus = load_corpus(DEV).unwrap();
    let obj = &corpus.projects[1].checkpoints[0].objects[0];
    let mut extraction = obj.extraction.clone();
    extraction.claims[2].anchors[0].start_utf8 += 1;
    assert!(extraction.validate(&obj.snapshot).is_err());
    let mut extraction = obj.extraction.clone();
    extraction.claims[2].quantifiers[0] = extraction.claims[4].quantifiers[0].clone();
    assert!(extraction.validate(&obj.snapshot).is_err());
    let mut extraction = obj.extraction.clone();
    extraction.claims[0].anchors[0].quote = "Invented".into();
    assert!(extraction.validate(&obj.snapshot).is_err());
    let mut snapshot = obj.snapshot.clone();
    snapshot.key.revision.0.push_str("-stale");
    assert!(obj.extraction.validate(&snapshot).is_err());
    let mut extraction = obj.extraction.clone();
    extraction.status = ExtractionStatus::Failed;
    assert!(extraction.validate(&obj.snapshot).is_err());
}

#[test]
fn rejects_closed_world_omissions_reversed_duplicate_and_invalid_evidence() {
    let mut corpus = load_corpus(DEV).unwrap();
    let removed = corpus.projects[0].checkpoints[0].pairs.pop().unwrap();
    assert!(corpus
        .validate()
        .unwrap_err()
        .contains("missing closed-world pairs"));
    corpus.projects[0].checkpoints[0].pairs.push(removed);
    let pair = &mut corpus.projects[0].checkpoints[0].pairs[0];
    pair.evidence[0].span.quote = "fabricated".into();
    assert!(corpus.validate().unwrap_err().contains("source span"));
    let mut corpus = load_corpus(DEV).unwrap();
    let step = &mut corpus.projects[0].checkpoints[0];
    let mut duplicate = step.pairs[0].pair.clone();
    duplicate.id = "swapped-input".into();
    std::mem::swap(&mut duplicate.a, &mut duplicate.b);
    std::mem::swap(&mut duplicate.a_revision, &mut duplicate.b_revision);
    step.pairs[2].pair = duplicate;
    assert!(corpus.validate().unwrap_err().contains("duplicate pair"));
}

#[test]
fn system_two_wins_disagreement_while_evidence_remains_an_independent_gate() {
    let corpus = load_corpus(DEV).unwrap();
    let step = &corpus.projects[0].checkpoints[1];
    let gold = &step.pairs[0];
    let pair = &gold.pair;
    let mut one = SystemOne {
        judgement: judgement(pair, Verdict::Classified(Label::NO_RELATION)),
        escalation: vec![EscalationReason::NegativeAudit],
    };
    let mut two = SystemTwo {
        judgement: judgement(pair, Verdict::Classified(gold.gold)),
    };
    assert_eq!(
        resolve(pair, &one, None),
        Resolution::Deferred { failure: None }
    );
    assert_eq!(
        resolve(pair, &one, Some(&two)),
        Resolution::Semantic {
            verdict: Verdict::Classified(gold.gold),
            from_system_two: true,
            disagreed: true,
        }
    );
    let a = (&step.objects[0].extraction, &step.objects[0].snapshot);
    let b = (&step.objects[1].extraction, &step.objects[1].snapshot);
    assert!(validate_evidence(pair, &two.judgement.evidence, a, b).is_err());
    two.judgement.evidence.clone_from(&gold.evidence);
    validate_evidence(pair, &two.judgement.evidence, a, b).unwrap();
    let mut wrong_project = b.1.clone();
    wrong_project.key.project.0 = "other-project".into();
    assert!(validate_evidence(pair, &two.judgement.evidence, a, (b.0, &wrong_project)).is_err());
    assert!(pair.validate(a, a).is_err());

    one.judgement.verdict = Verdict::Classified(gold.gold);
    two.judgement = judgement(pair, Verdict::Classified(Label::NO_RELATION));
    assert_eq!(
        resolve(pair, &one, Some(&two)),
        Resolution::Semantic {
            verdict: Verdict::Classified(Label::NO_RELATION),
            from_system_two: true,
            disagreed: true,
        }
    );
    two.judgement.verdict = Verdict::Failed(Failure::Timeout);
    assert_eq!(
        resolve(pair, &one, Some(&two)),
        Resolution::Deferred {
            failure: Some(Failure::Timeout)
        }
    );
    two.judgement.verdict = Verdict::Abstain;
    assert_eq!(
        resolve(pair, &one, Some(&two)),
        Resolution::Deferred { failure: None }
    );
    two.judgement.a.0 = "unexpected claim".into();
    assert_eq!(
        resolve(pair, &one, Some(&two)),
        Resolution::Deferred {
            failure: Some(Failure::MalformedOutput)
        }
    );
}

#[test]
fn evidence_cannot_drop_required_title_context() {
    let corpus = load_corpus(DEV).unwrap();
    let step = &corpus.projects[1].checkpoints[0];
    let gold = &step.pairs[0];
    let a = (&step.objects[0].extraction, &step.objects[0].snapshot);
    let b = (&step.objects[1].extraction, &step.objects[1].snapshot);
    validate_evidence(&gold.pair, &gold.evidence, a, b).unwrap();
    let mut evidence = gold.evidence.clone();
    evidence.retain(|item| item.role != crate::graph_v2::decision::EvidenceRole::Context);
    assert_eq!(
        validate_evidence(&gold.pair, &evidence, a, b),
        Err("evidence omits claim context or qualifiers")
    );
}

#[test]
fn confidence_and_competing_kind_flags_are_checked_without_a_universal_threshold() {
    let corpus = load_corpus(DEV).unwrap();
    let pair = &corpus.projects[0].checkpoints[0].pairs[0].pair;
    let mut one = SystemOne {
        judgement: judgement(pair, Verdict::Classified(Label::NO_RELATION)),
        escalation: vec![],
    };
    assert_eq!(
        resolve(pair, &one, None),
        Resolution::Semantic {
            verdict: Verdict::Classified(Label::NO_RELATION),
            from_system_two: false,
            disagreed: false,
        }
    );
    one.judgement.confidence.calibrated = Some(CalibratedConfidence {
        probability: 1.5,
        calibration_version: "v1".into(),
    });
    assert_eq!(
        resolve(pair, &one, None),
        Resolution::Deferred {
            failure: Some(Failure::MalformedOutput)
        }
    );
    one.judgement.confidence.calibrated = None;
    one.judgement.competing_kinds =
        BTreeSet::from([RelationKind::DependsOn, RelationKind::Supports]);
    assert_eq!(
        resolve(pair, &one, None),
        Resolution::Deferred { failure: None }
    );
    let mut wire = serde_json::to_value(&one).unwrap();
    wire["judgement"]["verdict"]["state"] = serde_json::json!("unsupported");
    assert!(serde_json::from_value::<SystemOne>(wire).is_err());
}

#[test]
fn audit_sampling_is_reproducible_with_configurable_stratum_rates() {
    let corpus = load_corpus(DEV).unwrap();
    let gold = &corpus.projects[0].checkpoints[0].pairs[0];
    let pair = &gold.pair;
    let select =
        |rate| AuditSample::select(19, "run", "contradiction-risk/bg", pair, rate).unwrap();
    assert_eq!(select(250_000).inverse_weight(), Some(4.0));
    assert!(!select(100_000).sampled);
    assert!(
        !AuditSample::select(20, "run", "contradiction-risk/bg", pair, 250_000)
            .unwrap()
            .sampled
    );
    assert!(!select(0).sampled);
    assert_eq!(select(1_000_000).inverse_weight(), Some(1.0));
    assert!(AuditSample::select(19, "run", "risk", pair, 1_000_001).is_err());
    let mut record = NegativeAudit {
        sample: select(1_000_000),
        candidate_id: pair.id.clone(),
        policy_version: "fixture".into(),
        system_one: Label::NO_RELATION,
        system_two: Some(Verdict::Classified(gold.gold)),
        cost_microusd: Some(1),
    };
    record.validate().unwrap();
    assert!(record.recovered_positive());
    record.sample = select(0);
    assert!(record.validate().is_err());
}

fn run_for(bytes: &[u8]) -> Run {
    let corpus = load_corpus(bytes).unwrap();
    Run {
        schema: RUN_SCHEMA.into(),
        metadata: RunMetadata {
            run_id: "scripted-fixture".into(),
            repository_revision: "56a2e6c415664b5c674df295a90bf58ce484f8f9".into(),
            corpus_version: corpus.version,
            corpus_sha256: digest(bytes),
            mode: Mode::Scripted,
            track: Track::V2Seven,
            seed: 0,
            stages: BTreeMap::from([(
                "fixture".into(),
                StageVersion {
                    provider: "fixture".into(),
                    model: "fixed".into(),
                    model_revision: Some("1".into()),
                    prompt_sha256: digest(b""),
                    config_sha256: digest(b"fixture configuration"),
                },
            )]),
        },
        claim_ranks: None,
        object_ranks: None,
        classifications: None,
        extractions: None,
        verified: None,
        cutoffs: vec![1, 3],
        total_cost_microusd: None,
    }
}

#[test]
fn scoring_distinguishes_missing_stage_from_missing_prediction_and_direction_errors() {
    let corpus = load_corpus(DEV).unwrap();
    let step = &corpus.projects[0].checkpoints[1];
    let gold = &step.pairs[0];
    let mut run = run_for(DEV);
    let report = serde_json::to_value(score(DEV, &run).unwrap()).unwrap();
    assert_eq!(report["classification"]["status"], "NOT_RUN");
    run.classifications = Some(BTreeMap::from([
        (
            gold.pair.id.clone(),
            Prediction::Label(Label::Relation {
                kind: RelationKind::Supersedes,
                direction: Direction::AToB,
            }),
        ),
        (step.pairs[1].pair.id.clone(), Prediction::Abstain),
    ]));
    run.claim_ranks = Some(BTreeMap::from([(gold.pair.id.clone(), 2)]));
    run.object_ranks = Some(BTreeMap::from([(
        step.id.clone(),
        vec![ObjectRank {
            a: step.objects[0].snapshot.key.object.clone(),
            b: step.objects[1].snapshot.key.object.clone(),
            rank: 1,
        }],
    )]));
    let report = serde_json::to_value(score(DEV, &run).unwrap()).unwrap();
    let classification = &report["classification"]["result"];
    assert_eq!(classification["confusion"]["supersedes"]["supersedes"], 1);
    assert_eq!(classification["confusion"]["no_relation"]["abstain"], 1);
    assert_eq!(classification["confusion"]["duplicates"]["missing"], 1);
    assert_eq!(classification["direction_accuracy"], 0.0);
    assert_eq!(classification["per_class"]["supersedes"]["f1"], 1.0);
    assert_eq!(classification["macro_f1"], 1.0 / 6.0);
    assert_eq!(classification["micro_relation_f1"], 0.0);
    assert_eq!(report["candidate_claim"]["result"][0]["hit"], 0);
    assert_eq!(report["candidate_claim"]["result"][1]["hit"], 1);
    assert_eq!(report["candidate_object"]["result"][0]["hit"], 1);
    assert_eq!(report["candidate_contradiction"]["result"][0]["hit"], 0);
    assert!(score(TRAIN, &run).is_err());
}

#[test]
fn graph_scorer_detects_stale_missing_and_duplicate_verified_and_calculates_cost() {
    let corpus = load_corpus(DEV).unwrap();
    let steps = &corpus.projects[0].checkpoints;
    let first = &steps[0].pairs[0];
    let second = &steps[1].pairs[0];
    let mut correct = judgement(&first.pair, Verdict::Classified(first.gold));
    correct.evidence.clone_from(&first.evidence);
    let mut stale = judgement(&second.pair, Verdict::Classified(second.gold));
    stale.evidence.clone_from(&first.evidence);
    let mut run = run_for(DEV);
    run.verified = Some(BTreeMap::from([
        (steps[0].id.clone(), vec![correct.clone(), correct]),
        (steps[1].id.clone(), vec![stale]),
    ]));
    run.total_cost_microusd = Some(42_000);
    let report = serde_json::to_value(score(DEV, &run).unwrap()).unwrap();
    let graph = &report["graph"]["result"];
    assert_eq!(graph["counts"]["tp"], 1);
    assert_eq!(graph["counts"]["fp"], 2);
    assert_eq!(graph["duplicate_verified"], 1);
    assert_eq!(graph["invalid_verified"], 1);
    assert_eq!(graph["missing_checkpoints"], 5);
    assert_eq!(graph["exact_graphs"], 0);
    assert_eq!(graph["cost_per_correct_verified_usd"], 0.042);
}

#[test]
fn extraction_score_detects_qualifier_loss_even_when_anchors_and_count_are_perfect() {
    let corpus = load_corpus(DEV).unwrap();
    let step = &corpus.projects[1].checkpoints[0];
    let gold = &step.objects[0];
    let mut extraction = gold.extraction.clone();
    extraction.claims[3].conditions.pop();
    let mut run = run_for(DEV);
    run.extractions = Some(BTreeMap::from([(
        step.id.clone(),
        BTreeMap::from([(gold.snapshot.key.object.clone(), extraction)]),
    )]));
    let report = serde_json::to_value(score(DEV, &run).unwrap()).unwrap();
    let extraction = &report["extraction"]["result"];
    assert_eq!(extraction["exact_atomic_count"], 1);
    assert_eq!(extraction["anchored_claims"]["counts"]["tp"], 5);
    assert_eq!(extraction["exact_claims"]["counts"]["tp"], 4);
    assert_eq!(extraction["exact_claims"]["counts"]["fp"], 1);
}

#[test]
fn common_six_excludes_supports_gold_without_treating_legacy_related_to_as_no_relation() {
    let corpus = load_corpus(TRAIN).unwrap();
    let negative = &corpus.projects[7].checkpoints[0].pairs[0];
    let mut run = run_for(TRAIN);
    run.metadata.track = Track::CommonSix;
    run.classifications = Some(BTreeMap::from([(
        negative.pair.id.clone(),
        Prediction::LegacyRelatedTo,
    )]));
    let report = serde_json::to_value(score(TRAIN, &run).unwrap()).unwrap();
    let classification = &report["classification"]["result"];
    assert!(classification["confusion"].get("supports").is_none());
    assert_eq!(
        classification["confusion"]["no_relation"]["legacy_related_to"],
        1
    );
    assert_eq!(classification["micro_relation_precision"], 0.0);
}
