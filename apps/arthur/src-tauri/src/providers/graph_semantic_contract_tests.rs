use super::*;
use crate::graph_v2::{
    classification::{self, ClaimSource, Observation},
    decision::EvidenceRole,
    semantic_contract::SemanticProof,
    verification::{Assessment, Finding, RoleAssessment},
};

pub(super) fn input(a: (&str, &str), b: (&str, &str)) -> classification::Input {
    let lab = Lab::new();
    let (_, mut inputs) = crate::storage::graph_v2_classification::tests::pair_inputs(&lab, 0);
    let mut input = inputs.remove(0);
    for (source, (text, predicate)) in [(&mut input.a, a), (&mut input.b, b)] {
        source.snapshot.body = text.into();
        source.claim.statement = text.into();
        source.claim.predicate = predicate.into();
        source.claim.anchors = vec![Span {
            field: Field::Body,
            start_utf8: 0,
            end_utf8: text.len(),
            quote: text.into(),
        }];
        source.claim.context.clear();
        source.claim.context_group = None;
        source.claim.conditions.clear();
        source.claim.quantifiers.clear();
        source.claim.scope = None;
        source.claim.time = None;
        source.claim.epistemic_status = crate::graph_v2::claims::EpistemicStatus::Asserted;
        update_projection(source);
    }
    input.validate().unwrap();
    input
}

fn update_projection(source: &mut ClaimSource) {
    source.extraction.claims = vec![source.claim.clone()];
    source.publication = fingerprint(&source.extraction);
}

pub(super) fn answer(input: &classification::Input, label: Label) -> classification::Answer {
    let (outcome, kind, direction) = match label {
        Label::Relation { kind, direction } => (
            classification::Outcome::Relation,
            Some(kind),
            Some(direction),
        ),
        Label::NoRelation { .. } => (classification::Outcome::NoRelation, None, None),
    };
    let references = ([
        (classification::Side::A, &input.a),
        (classification::Side::B, &input.b),
    ])
    .into_iter()
    .flat_map(|(side, source)| {
        [
            (false, source.claim.anchors.len()),
            (true, source.claim.context.len()),
        ]
        .into_iter()
        .flat_map(move |(context, len)| {
            (0..len).map(move |index| classification::AnchorRef {
                side,
                context,
                index,
            })
        })
    })
    .collect::<Vec<_>>();
    let positive = kind.is_some();
    classification::Answer {
        drex_scores: None,
        reading: None,
        candidate_id: input.pair.id.clone(),
        outcome,
        kind,
        direction,
        evidence: if positive { references.clone() } else { vec![] },
        applicability: if positive { vec![] } else { references },
        confidence: None,
        uncertainties: vec![],
        competing_kinds: BTreeSet::new(),
        reason: if positive {
            classification::Reason::PredicateSatisfied
        } else {
            classification::Reason::NoPredicateApplies
        },
    }
}

fn observation(input: classification::Input, label: Label) -> Observation {
    let answer = answer(&input, label)
        .semantic(&input, &config().s2)
        .unwrap();
    Observation {
        input,
        one: None,
        two: Some(answer.clone()),
        effective: Some(answer),
        route: None,
        failure: None,
        awaiting_verification: true,
    }
}

fn request_and_answer(
    input: classification::Input,
    kind: RelationKind,
    direction: Direction,
) -> (verification::Request, Assessment) {
    let label = Label::Relation { kind, direction };
    let observation = observation(input, label);
    let mut evidence = observation.input.evidence();
    if let Some((a, role)) = verification::required_role(kind, direction) {
        let claim = if a {
            &observation.input.a.claim.id
        } else {
            &observation.input.b.claim.id
        };
        for item in &mut evidence {
            if &item.claim == claim && item.role == EvidenceRole::Assertion {
                item.role = role;
            }
        }
    }
    let request = verification::Request {
        attempt: "offline-contract".into(),
        policy: verification::POLICY,
        rubric: verification::rubric(kind),
        observation,
    };
    let answer = Assessment {
        reading: None,
        attempt: request.attempt.clone(),
        kind,
        direction,
        predicate: Finding::Satisfied,
        applicability: Finding::Satisfied,
        primary: Finding::Satisfied,
        independent: Some(label),
        roles: Some(RoleAssessment::for_relation(kind, direction)),
        proof: Some(SemanticProof::fixture(
            &request.observation.input,
            kind,
            direction,
            &evidence,
        )),
        evidence,
        reason: Reason::Grounded,
    };
    (request, answer)
}

fn adjudicate(
    request: &verification::Request,
    answer: &Assessment,
) -> Result<(Status, Reason), Reason> {
    verification::assess(request, &serde_json::to_vec(answer).unwrap())
        .map(|(status, answer)| (status, answer.reason))
}

// Each row supplies new, separate fixture prose, unrelated to the benchmark
// cases. These specify the admission contract and are not model quality labels.
pub(super) const CONTRASTS: [((&str, &str), (&str, &str), RelationKind, bool); 6] = [
    (
        ("The lab logs humidity every morning at 8.", "logs"),
        ("The lab logs humidity every morning.", "logs"),
        RelationKind::Extends,
        false,
    ),
    (
        (
            "Опитите показаха, че клапанът пропуска пара при ниско налягане.",
            "показаха",
        ),
        ("Опитите показаха, че клапанът пропуска пара.", "показаха"),
        RelationKind::Extends,
        false,
    ),
    (
        (
            "Three trials showed that the spare pump starts under load.",
            "showed",
        ),
        ("The spare pump can start under load.", "can start"),
        RelationKind::Supports,
        true,
    ),
    (
        (
            "Три теста показаха, че лампата свети във влажна среда.",
            "показаха",
        ),
        ("Лампата може да свети във влажна среда.", "може да свети"),
        RelationKind::Supports,
        true,
    ),
    (
        (
            "The recorded trials at dawn document rising pressure.",
            "document",
        ),
        ("The pressure rises at dawn.", "rises"),
        RelationKind::Extends,
        true,
    ),
    (
        (
            "Измерванията от сутрешната смяна описват покачване на нивото.",
            "описват",
        ),
        ("Нивото се покачва през сутрешната смяна.", "се покачва"),
        RelationKind::Extends,
        true,
    ),
];

#[test]
fn contrasts_require_bilateral_roles_and_keep_empirical_refinements_admissible() {
    for (a, b, kind, competition) in CONTRASTS {
        for direction in [Direction::AToB, Direction::BToA] {
            let (left, right) = if direction == Direction::AToB {
                (a, b)
            } else {
                (b, a)
            };
            let (request, mut answer) = request_and_answer(input(left, right), kind, direction);
            let ambiguity_fixture = competition && kind == RelationKind::Extends;
            if ambiguity_fixture {
                answer.roles.as_mut().unwrap().contrast = verification::Contrast::Ambiguous;
                assert_eq!(
                    adjudicate(&request, &answer),
                    Ok((Status::Suggested, Reason::AmbiguousPrimary))
                );
            } else {
                assert_eq!(
                    adjudicate(&request, &answer),
                    Ok((Status::Verified, Reason::Grounded))
                );
                answer.roles = None;
                assert_eq!(
                    adjudicate(&request, &answer),
                    Ok((Status::Suggested, Reason::AmbiguousPrimary))
                );
            }
            if kind == RelationKind::Supports {
                let (request, answer) =
                    request_and_answer(input(left, right), RelationKind::Extends, direction);
                // A verifier that confidently calls an obvious reporting
                // frame a refinement still cannot promote it to Verified.
                assert_eq!(
                    adjudicate(&request, &answer),
                    Ok((Status::Suggested, Reason::AmbiguousPrimary))
                );
            }
        }
    }
}

fn anchored_condition(
    input: &mut classification::Input,
    kind: crate::graph_v2::claims::ConditionKind,
    phrase: &str,
    prerequisite_subject: &str,
) {
    let start = input.a.snapshot.body.find(phrase).unwrap();
    input
        .a
        .claim
        .conditions
        .push(crate::graph_v2::claims::Condition {
            kind,
            source: Span {
                field: Field::Body,
                start_utf8: start,
                end_utf8: start + phrase.len(),
                quote: phrase.into(),
            },
        });
    input.b.claim.subject = prerequisite_subject.into();
    update_projection(&mut input.a);
    update_projection(&mut input.b);
}

#[test]
fn negated_necessary_conditions_hold_negatives_for_review_without_fabricating_edges() {
    use crate::graph_v2::claims::ConditionKind::{If, OnlyWhen, Unless};
    for (a,b,condition,phrase,subject,requires_review) in [
        (("Only if an active temperature probe is present may cooling start.", "may start"),
         ("An active temperature probe is present.", "is present"),OnlyWhen,"active temperature probe is present","temperature probe",true),
        (("The press does not start without a closed safety guard.","does not start"),
         ("A closed safety guard is in place.","is in place"),Unless,"closed safety guard","safety guard",true),
        (("Помпата не тръгва без поставен предпазен капак.","не тръгва"),
         ("Предпазен капак е поставен.","е поставен"),Unless,"поставен предпазен капак","предпазен капак",true),
        (("Cooling starts if an active temperature probe is present, or when the manual switch is pressed.","starts"),
         ("An active temperature probe is present.","is present"),If,"active temperature probe is present","temperature probe",false),
        (("The press does not start without a closed safety guard.","does not start"),
         ("A humidity reading is available.","is available"),Unless,"closed safety guard","humidity reading",false),
    ] {
        let mut input = input(a,b);
        anchored_condition(&mut input,condition,phrase,subject);
        if condition == Unless {
            input.a.claim.polarity = crate::graph_v2::claims::Polarity::Negative;
            update_projection(&mut input.a);
        }
        let mut o = observation(input,Label::NO_RELATION);
        o.decide();
        assert_eq!(o.negative_requires_dependency_review(),requires_review);
        assert_eq!(o.effective.is_none(),requires_review);
        assert_eq!(o.awaiting_verification,!requires_review);
    }
}

#[test]
fn indexed_citations_preserve_utf8_spans_and_explain_rejection_without_source_text() {
    let mut input = input(
        ("Измерването отчете спад на налягането.", "отчете"),
        (
            "От спада следва, че филтърът трябва да се провери.",
            "следва",
        ),
    );
    let body = input.b.snapshot.body.clone();
    let start = body.find("филтърът").unwrap();
    input.b.claim.anchors[0].start_utf8 = start;
    input.b.claim.anchors[0].quote = body[start..].into();
    input.b.claim.context.push(Span {
        field: Field::Body,
        start_utf8: 0,
        end_utf8: start,
        quote: body[..start].into(),
    });
    update_projection(&mut input.b);
    let (request, expected) = request_and_answer(input, RelationKind::DerivedFrom, Direction::BToA);
    let wire = json!({"outcome":"relation","kind":"derived_from","direction":"b_to_a",
    "applicability":"satisfied","roles":expected.roles,"proof":verifier_wire::fixture_proof(expected.proof.as_ref().unwrap()),
    "evidence":[
        {"anchor":{"side":"a","context":false,"index":0},"role":"premise"},
        {"anchor":{"side":"b","context":false,"index":0},"role":"assertion"},
        {"anchor":{"side":"b","context":true,"index":0},"role":"context"}
    ]});
    let parse = |wire: &Value| {
        verifier_wire::normalize(
            &serde_json::to_vec(&json!({"assessment":wire})).unwrap(),
            &request,
        )
    };
    let bytes = parse(&wire).unwrap();
    let (status, loaded) = verification::assess(&request, &bytes).unwrap();
    assert_eq!(status, Status::Verified);
    assert_eq!(loaded.evidence[1].span.start_utf8, start);
    assert_eq!(loaded.evidence[2].span.quote, &body[..start]);
    for (slot, field, value, error) in [
        (2, "role", json!("premise"), Failure::CitationRoleMismatch),
        (1, "index", json!(35), Failure::InvalidSpan),
    ] {
        let mut bad = wire.clone();
        if field == "role" {
            bad["evidence"][slot][field] = value;
        } else {
            bad["evidence"][slot]["anchor"][field] = value;
        }
        assert_eq!(parse(&bad), Err(error));
    }
    let mut wrong_end = wire.clone();
    wrong_end["evidence"][0]["role"] = json!("assertion");
    wrong_end["evidence"][1]["role"] = json!("premise");
    assert_eq!(parse(&wrong_end), Err(Failure::CitationSourceMismatch));
    let mut missing = wire;
    missing["evidence"].as_array_mut().unwrap().pop();
    assert_eq!(parse(&missing), Err(Failure::MissingEvidence));
    let mut bad_span = loaded;
    bad_span.evidence[1].span.start_utf8 += 1;
    assert_eq!(adjudicate(&request, &bad_span), Err(Reason::InvalidSpan));
}

#[test]
#[ignore = "offline replay of the saved $1 regression journal"]
fn replay_saved_semantic_reliability_decisions() {
    let path = std::env::var_os("ARTHUR_CG2_FINAL_REPLAY_EVENTS").expect("saved events.jsonl");
    let bytes = fs::read(path).unwrap();
    assert_eq!(
        crate::graph_v2::benchmark::digest(&bytes),
        "4f2c2eb699c1f07ae197670774768233c689815672d6907dd9f97c06fd32cfc3"
    );
    let events: Vec<Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let find = |case, state| {
        events
            .iter()
            .find(|event| event["case"] == case && event["state"] == state)
            .unwrap()
    };

    let dependency = find("17", "classification_result");
    let mut observation: Observation =
        serde_json::from_value(dependency["observation"].clone()).unwrap();
    assert!(observation.effective.is_some());
    observation.decide();
    assert!(observation.negative_requires_dependency_review());
    assert!(observation.effective.is_none());
    assert!(!observation.awaiting_verification);

    let saved = find("41", "decision");
    assert_eq!(saved["status"], "verified");
    let edge = &saved["edge"];
    let observation: Observation = serde_json::from_value(edge["observation"].clone()).unwrap();
    let mut assessment: Assessment = serde_json::from_value(edge["assessment"].clone()).unwrap();
    let request = verification::Request {
        attempt: assessment.attempt.clone(),
        policy: verification::POLICY,
        rubric: verification::rubric(assessment.kind),
        observation,
    };
    // Test the same independent verdict even when its claimed roles
    // now satisfy the new schema.
    assessment.roles = Some(RoleAssessment::for_relation(
        assessment.kind,
        assessment.direction,
    ));
    assert_eq!(
        adjudicate(&request, &assessment),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );

    let saved = find("26", "decision");
    assert_eq!(saved["reason"], "invalid_citation");
    let input: Observation = serde_json::from_value(saved["edge"]["observation"].clone()).unwrap();
    let (request, expected) =
        request_and_answer(input.input, RelationKind::DerivedFrom, Direction::BToA);
    let wire = json!({"outcome":"relation","kind":"derived_from","direction":"b_to_a",
    "applicability":"satisfied","roles":expected.roles,"proof":verifier_wire::fixture_proof(expected.proof.as_ref().unwrap()),
    "evidence":[
        {"anchor":{"side":"a","context":false,"index":0},"role":"premise"},
        {"anchor":{"side":"b","context":false,"index":0},"role":"assertion"},
        {"anchor":{"side":"b","context":true,"index":0},"role":"context"}
    ]});
    let valid = verifier_wire::normalize(
        &serde_json::to_vec(&json!({"assessment":wire})).unwrap(),
        &request,
    )
    .unwrap();
    let (status, normalized) = verification::assess(&request, &valid).unwrap();
    assert_eq!(status, Status::Verified);
    assert_eq!(
        normalized.evidence[2].span,
        request.observation.input.b.claim.context[0]
    );
}

#[test]
fn targeted_follow_up_request_ceiling_fits_one_dollar() {
    let cfg = config();
    let input_cap = 24_576;
    let p4 = estimated_cost(
        &cfg.verification,
        input_cap,
        cfg.verification.max_output_tokens.into(),
    );
    let s2 = estimated_cost(&cfg.s2, input_cap, cfg.s2.max_output_tokens.into());
    let reservation = (CONTRASTS.len() as u128 + 3) * p4 + s2;
    assert_eq!(reservation, 774_144);
    assert!(reservation <= 1_000_000);
}

#[test]
fn fresh_evidence_contract_requires_discrimination_scope_and_dual_citations() {
    use crate::graph_v2::semantic_contract::{RivalReason, SubjectLink};
    // The test and proposition name their shared technical subject in different languages.
    let mixed = input(
        (
            "Тестовете на помпа P9 показаха поток при ниско налягане.",
            "показаха поток",
        ),
        ("Pump P9 can sustain flow at low pressure.", "sustain flow"),
    );
    let (request, valid) = request_and_answer(mixed, RelationKind::Supports, Direction::AToB);
    assert_eq!(
        adjudicate(&request, &valid),
        Ok((Status::Verified, Reason::Grounded))
    );
    let mut insufficient = valid.clone();
    insufficient.proof.as_mut().unwrap().subject = SubjectLink::Unlinked;
    assert_eq!(
        adjudicate(&request, &insufficient),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let mut competing = valid.clone();
    competing.proof.as_mut().unwrap().rivals[0].reason = RivalReason::Unresolved;
    assert_eq!(
        adjudicate(&request, &competing),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let mut missing = valid.clone();
    missing.proof.as_mut().unwrap().rivals.pop();
    assert_eq!(
        adjudicate(&request, &missing),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let mut wrong_side = valid.clone();
    let alternative = &mut wrong_side.proof.as_mut().unwrap().rivals[0];
    alternative.b_evidence = alternative.a_evidence;
    assert_eq!(
        adjudicate(&request, &wrong_side),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let mut scope = valid.clone();
    scope.proof.as_mut().unwrap().conditions = Finding::Uncertain;
    assert_eq!(
        adjudicate(&request, &scope),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let mut modality = valid;
    modality.proof.as_mut().unwrap().b_modality = crate::graph_v2::claims::Modality::Hypothesis;
    assert_eq!(
        adjudicate(&request, &modality),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );

    let (request, answer) = request_and_answer(
        input(
            (
                "Измерванията от април отчитат спад от 3 kPa при затворен вентил.",
                "отчитат спад от 3 kPa",
            ),
            (
                "Измерванията от април отчитат спад от 3 kPa.",
                "отчитат спад от 3 kPa",
            ),
        ),
        RelationKind::Extends,
        Direction::AToB,
    );
    assert_eq!(
        adjudicate(&request, &answer),
        Ok((Status::Verified, Reason::Grounded))
    );

    let (request, answer) = request_and_answer(
        input(
            (
                "The workshop records ramp temperature with a calibrated thermocouple.",
                "records ramp temperature",
            ),
            (
                "The workshop records ramp temperature.",
                "records ramp temperature",
            ),
        ),
        RelationKind::Extends,
        Direction::AToB,
    );
    assert_eq!(
        adjudicate(&request, &answer),
        Ok((Status::Verified, Reason::Grounded))
    );
}

#[test]
fn fresh_lineage_veto_rejects_reverse_even_when_roles_and_citations_agree() {
    let mut target = input(
        ("The lab selected seal K based on the recorded pressure loss. Уплътнение K намали загубата на налягане.",
            "selected seal K"),
        ("Уплътнение K намали загубата на налягане.", "намали загубата"),
    );
    let body = target.a.snapshot.body.clone();
    let start = body.find("Уплътнение").unwrap();
    target.a.claim.anchors[0].end_utf8 = start - 1;
    target.a.claim.anchors[0].quote = body[..start - 1].into();
    target.a.claim.statement = body[..start - 1].into();
    target.a.claim.context.push(Span {
        field: Field::Body,
        start_utf8: start,
        end_utf8: body.len(),
        quote: body[start..].into(),
    });
    update_projection(&mut target.a);
    let (right, answer) =
        request_and_answer(target.clone(), RelationKind::DerivedFrom, Direction::AToB);
    assert_eq!(
        adjudicate(&right, &answer),
        Ok((Status::Verified, Reason::Grounded))
    );
    let (wrong, answer) = request_and_answer(target, RelationKind::DerivedFrom, Direction::BToA);
    assert_eq!(
        adjudicate(&wrong, &answer),
        Ok((Status::Rejected, Reason::PredicateFailed))
    );
}

#[test]
fn fresh_dependency_contract_distinguishes_sufficiency_and_rejects_reversed_necessity() {
    use crate::graph_v2::claims::ConditionKind::{If, OnlyWhen};
    let mut necessary = input(
        (
            "The test cabinet energizes only when a pressure seal is installed.",
            "energizes",
        ),
        ("A pressure seal is installed.", "is installed"),
    );
    anchored_condition(
        &mut necessary,
        OnlyWhen,
        "pressure seal is installed",
        "pressure seal",
    );
    let (right, answer) =
        request_and_answer(necessary.clone(), RelationKind::DependsOn, Direction::AToB);
    assert_eq!(
        adjudicate(&right, &answer),
        Ok((Status::Verified, Reason::Grounded))
    );
    let (wrong, answer) = request_and_answer(necessary, RelationKind::DependsOn, Direction::BToA);
    assert_eq!(
        adjudicate(&wrong, &answer),
        Ok((Status::Rejected, Reason::PredicateFailed))
    );
    let mut exception = input(
        (
            "The shutters close unless the override lever is engaged.",
            "close",
        ),
        ("The override lever is engaged.", "is engaged"),
    );
    anchored_condition(
        &mut exception,
        crate::graph_v2::claims::ConditionKind::Unless,
        "override lever is engaged",
        "override lever",
    );
    let mut negative = observation(exception, Label::NO_RELATION);
    negative.decide();
    assert!(!negative.negative_requires_dependency_review());

    let mut sufficient = input(
        (
            "The isolated circuit starts if the auxiliary switch closes, or if its timer expires.",
            "starts",
        ),
        ("The auxiliary switch closes.", "closes"),
    );
    anchored_condition(
        &mut sufficient,
        If,
        "auxiliary switch closes",
        "auxiliary switch",
    );
    let (request, answer) =
        request_and_answer(sufficient, RelationKind::DependsOn, Direction::AToB);
    assert_eq!(
        adjudicate(&request, &answer),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
}

#[test]
fn blind_negative_keeps_a_proposed_prerequisite_open() {
    let fixture = input(
        (
            "The cabinet must stay locked without a seal.",
            "must stay locked",
        ),
        ("Пломбата е поставена.", "е поставена"),
    );
    let (request, mut answer) =
        request_and_answer(fixture, RelationKind::DependsOn, Direction::AToB);
    answer.independent = Some(Label::NO_RELATION);
    answer.proof = None;
    answer.roles = None;
    answer.predicate = Finding::Failed;
    answer.primary = Finding::Failed;
    answer.reason = Reason::PredicateFailed;
    let (status, normalized) =
        verification::assess(&request, &serde_json::to_vec(&answer).unwrap()).unwrap();
    assert_eq!(status, Status::Suggested);
    assert_eq!(normalized.reason, Reason::DependencyReviewRequired);
    assert_eq!(
        adjudicate(&request, &normalized),
        Ok((status, normalized.reason))
    );
}

#[test]
fn independent_competitor_requires_its_own_roles_and_citations_to_reject() {
    let fixture = input(CONTRASTS[3].0, CONTRASTS[3].1);
    let (request, _) = request_and_answer(fixture.clone(), RelationKind::Extends, Direction::AToB);
    let (_, mut answer) = request_and_answer(fixture, RelationKind::Supports, Direction::AToB);
    answer.kind = RelationKind::Extends;
    answer.predicate = Finding::Failed;
    answer.primary = Finding::Failed;
    answer.reason = Reason::PredicateFailed;
    assert_eq!(
        adjudicate(&request, &answer),
        Ok((Status::Rejected, Reason::PredicateFailed))
    );
    let mut without_proof = answer.clone();
    without_proof.proof = None;
    for item in &mut answer.evidence {
        if item.role == EvidenceRole::Premise {
            item.role = EvidenceRole::Assertion;
        }
    }
    for incomplete in [without_proof, answer] {
        assert_eq!(
            adjudicate(&request, &incomplete),
            Ok((Status::Suggested, Reason::AmbiguousPrimary))
        );
    }
}

#[test]
#[ignore = "offline replay of saved standing v6 qualification"]
fn replay_standing_qualification_v6() {
    let path =
        std::env::var_os("ARTHUR_CG2_STANDING_V6_REPLAY_EVENTS").expect("saved v6 events.jsonl");
    let bytes = fs::read(path).unwrap();
    assert_eq!(
        crate::graph_v2::benchmark::digest(&bytes),
        "cffb62e10918c23de4eafefff6a2db6a6363a9fa1ef2eef10fcb79edd7816ff5"
    );
    let expected = [
        ("17", Status::Suggested, Reason::DependencyReviewRequired),
        ("26", Status::Suggested, Reason::AmbiguousPrimary),
        ("41", Status::Suggested, Reason::AmbiguousPrimary),
        ("en-ambiguous", Status::Suggested, Reason::AmbiguousPrimary),
        ("bg-report-extension", Status::Verified, Reason::Grounded),
        ("bg-en-support", Status::Verified, Reason::Grounded),
    ];
    let events: Vec<Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for (case, status, reason) in expected {
        let edge = &events
            .iter()
            .find(|event| event["state"] == "decision" && event["case"] == case)
            .unwrap()["edge"];
        let answer: Assessment = serde_json::from_value(edge["assessment"].clone()).unwrap();
        let request = verification::Request {
            attempt: answer.attempt.clone(),
            policy: verification::POLICY,
            rubric: verification::rubric(answer.kind),
            observation: serde_json::from_value(edge["observation"].clone()).unwrap(),
        };
        assert_eq!(
            adjudicate(&request, &answer),
            Ok((status, reason)),
            "{case}"
        );
    }
}

#[test]
#[ignore = "offline replay of the saved final v3 qualification"]
fn replay_final_qualification_v4() {
    let path = std::env::var_os("ARTHUR_CG2_V4_REPLAY_EVENTS").expect("saved v3 events.jsonl");
    let bytes = fs::read(path).unwrap();
    assert_eq!(
        crate::graph_v2::benchmark::digest(&bytes),
        "51c81260319e2c50876b5fcc31af11e63ccbbafd34e5d764c266e1ffed3c596c"
    );
    let events: Vec<Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let find = |case, state| {
        events
            .iter()
            .rev()
            .find(|event| event["case"] == case && event["state"] == state)
            .unwrap()
    };

    let mut dependency: Observation =
        serde_json::from_value(find("17", "classification_result")["observation"].clone()).unwrap();
    dependency.decide();
    assert!(dependency.negative_requires_dependency_review() && dependency.effective.is_none());

    let lineage: Observation =
        serde_json::from_value(find("26", "decision")["edge"]["observation"].clone()).unwrap();
    let (reversed, valid_shape) = request_and_answer(
        lineage.input.clone(),
        RelationKind::DerivedFrom,
        Direction::AToB,
    );
    assert_eq!(
        adjudicate(&reversed, &valid_shape),
        Ok((Status::Rejected, Reason::PredicateFailed))
    );
    let (correct, valid_shape) =
        request_and_answer(lineage.input, RelationKind::DerivedFrom, Direction::BToA);
    assert_eq!(
        adjudicate(&correct, &valid_shape),
        Ok((Status::Verified, Reason::Grounded))
    );

    for case in ["41", "en-ambiguous"] {
        let saved = find(case, "decision");
        let observation: Observation =
            serde_json::from_value(saved["edge"]["observation"].clone()).unwrap();
        let (request, agreeing) =
            request_and_answer(observation.input, RelationKind::Extends, Direction::AToB);
        // Even a model answer with compatible role labels and rival slots
        // cannot override the mismatch in stored predicate structure.
        assert_eq!(
            adjudicate(&request, &agreeing),
            Ok((Status::Suggested, Reason::AmbiguousPrimary))
        );
    }
}

mod scr {
    use super::*;
    use crate::graph_v2::semantic_representation::{Endpoint, Frame, Link, Reading, Role, Scope};
    use crate::providers::graph_semantic;

    fn reading(link: Link, a: Role, b: Role, input: &classification::Input) -> Reading {
        let endpoint = |role, source: &ClaimSource| Endpoint {
            role,
            assertion: 0,
            additional_assertions: vec![],
            context: (0..source.claim.context.len()).collect(),
        };
        Reading {
            a: endpoint(a, &input.a),
            b: endpoint(b, &input.b),
            link,
            scope: Scope::Applicable,
        }
    }

    fn classified(
        input: classification::Input,
        reading: &Reading,
    ) -> (verification::Request, Label) {
        let source = classification::Request {
            id: "scr-stage-two".into(),
            stage: Stage::Two,
            inputs: vec![input.clone()],
            prior: vec![],
            reasons: vec![],
        };
        let provider = config().s2;
        let reply = Completion {
            bytes: serde_json::to_vec(&json!({"answers":[{
                "candidate_id":input.pair.id,"reading":Frame::scripted(reading)
            }]}))
            .unwrap(),
            reported_model: provider.revision.clone().unwrap(),
            input_tokens: Some(0),
            output_tokens: Some(0),
        };
        let completed = graph_semantic::normalize_scr(reply, &source)
            .unwrap_or_else(|failure| panic!("classification normalization: {:?}", failure.reason));
        let effective = classification::parse(&completed.bytes, &source.inputs, &provider)
            .unwrap()
            .remove(&input.pair.id)
            .unwrap()
            .unwrap();
        assert_eq!(effective.reading.as_ref(), Some(reading));
        let Verdict::Classified(label @ Label::Relation { kind, .. }) = effective.judgement.verdict
        else {
            panic!("expected a positive source interpretation");
        };
        let mut observation = observation(input, label);
        observation.effective = Some(effective);
        assert!(verification::grounding(
            &observation,
            &observation.effective.as_ref().unwrap().judgement.evidence
        ));
        let request = verification::Request {
            attempt: "scr-stage-four".into(),
            policy: verification::POLICY,
            rubric: verification::rubric(kind),
            observation,
        };
        (request, label)
    }

    fn provider_reply(request: &verification::Request, reading: &Reading) -> Value {
        use crate::graph_v2::semantic_contract::{rivals, RivalReason, SubjectLink};
        let input = &request.observation.input;
        let proof = match reading.label(input).unwrap() {
            Some(Label::Relation { kind, .. }) => {
                let mut findings = serde_json::Map::new();
                for &rival in rivals(kind) {
                    let key = serde_json::to_value(rival)
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .into();
                    findings.insert(
                        key,
                        json!({
                            "reason":RivalReason::exclusion(kind,rival),
                            "a_evidence":reading.a.assertion,"b_evidence":reading.b.assertion
                        }),
                    );
                }
                json!({"a_modality":input.a.claim.modality,"b_modality":input.b.claim.modality,
                    "subject":if kind == RelationKind::Extends { SubjectLink::SameReferent }
                        else { SubjectLink::ExplicitlyLinked },
                    "rivals":findings,"other_competitor_unresolved":false})
            }
            _ => Value::Null,
        };
        json!({"assessment":{"reading":reading,"proof":proof}})
    }

    fn verify(request: &verification::Request, reply: Value) -> Result<(Status, Reason), Failure> {
        let normalized =
            verifier_wire::scr_normalize(&serde_json::to_vec(&reply).unwrap(), request)?;
        let (status, final_assessment) = verification::assess(request, &normalized).unwrap();
        Ok((status, final_assessment.reason))
    }

    #[test]
    fn fresh_readings_resolve_all_directional_roles_and_hold_ambiguity() {
        use Link::*;
        use RelationKind as K;
        use Role::*;
        let examples = [
            (
                (
                    "Без контролен печат архивът не приема заявката.",
                    "не приема",
                ),
                ("Контролният печат е положен.", "е положен"),
                ActionForbiddenWithoutCondition,
                GovernedAction,
                RequiredCondition,
                K::DependsOn,
            ),
            (
                ("The audit measured a temperature drop.", "measured"),
                (
                    "Въз основа на измерения спад комисията избра вариант C.",
                    "избра",
                ),
                ExplicitInference,
                OriginatingPremise,
                InferredConclusion,
                K::DerivedFrom,
            ),
            (
                (
                    "Седем изпитвания показаха, че платформата издържа тежестта.",
                    "показаха",
                ),
                ("The platform can hold the weight.", "can hold"),
                ObservationBearsOnSeparateProposition,
                ObservedEvidence,
                SupportedProposition,
                K::Supports,
            ),
            (
                (
                    "The inspection recorded a cracked hinge on the lower door.",
                    "recorded",
                ),
                ("The inspection recorded a cracked hinge.", "recorded"),
                SamePropositionRefined,
                RefinedProposition,
                BaseProposition,
                K::Extends,
            ),
            (
                ("Правило Z3 отменя остарялото правило Z1.", "отменя"),
                ("Правило Z1 важи за товарния вход.", "важи"),
                ExplicitReplacement,
                ReplacementRule,
                ReplacedRule,
                K::Supersedes,
            ),
            (
                ("The east gate stays closed overnight.", "stays closed"),
                (
                    "През нощта източната порта остава затворена.",
                    "остава затворена",
                ),
                EquivalentCommitments,
                EquivalentProposition,
                EquivalentProposition,
                K::Duplicates,
            ),
            (
                (
                    "The control log says the night shift ended at 04:00.",
                    "ended",
                ),
                (
                    "The same control log says the night shift did not end at 04:00.",
                    "did not end",
                ),
                IncompatibleCommitments,
                IncompatibleProposition,
                IncompatibleProposition,
                K::Contradicts,
            ),
        ];
        for (a, b, link, a_role, b_role, kind) in examples {
            let source = input(a, b);
            let interpreted = reading(link, a_role, b_role, &source);
            let (request, label) = classified(source, &interpreted);
            assert_eq!(
                label,
                Label::Relation {
                    kind,
                    direction: if kind.symmetric() {
                        Direction::Symmetric
                    } else if kind == K::DerivedFrom {
                        Direction::BToA
                    } else {
                        Direction::AToB
                    },
                }
            );
            // Role-frame fixtures establish interpretation, but old wire proofs
            // do not carry policy-11 selected endpoint evidence for these kinds.
            let expected = if crate::graph_v2::proposition_contract::required(kind) {
                (Status::Suggested, Reason::AmbiguousPrimary)
            } else {
                (Status::Verified, Reason::Grounded)
            };
            assert_eq!(
                verify(&request, provider_reply(&request, &interpreted)),
                Ok(expected)
            );
            if kind == K::DerivedFrom {
                let mut reversed = interpreted.clone();
                std::mem::swap(&mut reversed.a.role, &mut reversed.b.role);
                assert_eq!(
                    reversed.label(&request.observation.input),
                    Ok(Some(Label::Relation {
                        kind,
                        direction: Direction::AToB,
                    }))
                );
                assert_eq!(
                    verify(&request, provider_reply(&request, &reversed)),
                    Ok((Status::Suggested, Reason::SemanticInterpretationMismatch))
                );
            }
            let mut ambiguous = interpreted.clone();
            ambiguous.a.role = Ambiguous;
            assert_eq!(
                verify(&request, provider_reply(&request, &ambiguous)),
                Ok((Status::Suggested, Reason::SemanticInterpretationMismatch))
            );
            let mut invalid = provider_reply(&request, &interpreted);
            invalid["assessment"]["reading"]["b"]["assertion"] = json!(100);
            assert_eq!(verify(&request, invalid), Err(Failure::InvalidCitation));
        }
    }

    #[test]
    fn scr_scope_rivals_sufficiency_and_blinding_are_enforced() {
        let source = input(
            ("Trials on the indoor sensor showed a 10 m range.", "showed"),
            ("Вътрешният датчик има обхват от 10 метра.", "има"),
        );
        let observation = reading(
            Link::ObservationBearsOnSeparateProposition,
            Role::ObservedEvidence,
            Role::SupportedProposition,
            &source,
        );
        let (request, _) = classified(source.clone(), &observation);
        let mut proof = provider_reply(&request, &observation);
        proof["assessment"]["proof"]["rivals"]["extends"]["b_evidence"] = json!(19);
        assert_eq!(
            verify(&request, proof),
            Ok((Status::Suggested, Reason::AmbiguousPrimary))
        );
        let mut incompatible = observation.clone();
        incompatible.scope = Scope::Incompatible;
        assert_eq!(
            verify(&request, provider_reply(&request, &incompatible)),
            Ok((Status::Suggested, Reason::SemanticInterpretationMismatch))
        );

        let trigger = input(
            (
                "The hopper opens if the green pedal is pressed or if its timer expires.",
                "opens",
            ),
            ("Натиснат е зеленият педал.", "натиснат е"),
        );
        let sufficiency = reading(
            Link::ConditionSufficientOnly,
            Role::GovernedAction,
            Role::SufficientTrigger,
            &trigger,
        );
        assert_eq!(sufficiency.label(&trigger), Ok(None));

        let (other, _) = request_and_answer(source, RelationKind::Extends, Direction::BToA);
        assert_eq!(
            verifier_wire::reading_body(&config().verification, &request),
            verifier_wire::reading_body(&config().verification, &other)
        );
        assert_eq!(
            verifier_wire::proof_body(
                &config().verification,
                &request,
                &observation,
                RelationKind::Supports
            ),
            verifier_wire::proof_body(
                &config().verification,
                &other,
                &observation,
                RelationKind::Supports
            ),
        );
    }

    #[test]
    fn neutral_reading_carries_context_but_proof_must_review_it() {
        let mut source = input(
            ("The prototype moved three millimeters.", "moved"),
            (
                "Since the prototype moved three millimeters, the team chose a wider spacer.",
                "chose",
            ),
        );
        let statement = &source.b.snapshot.body;
        let split = statement.find("the team").unwrap();
        source.b.claim.anchors[0].start_utf8 = split;
        source.b.claim.anchors[0].quote = statement[split..].into();
        source.b.claim.statement = statement[split..].into();
        source.b.claim.context.push(Span {
            field: Field::Body,
            start_utf8: 0,
            end_utf8: split - 1,
            quote: statement[..split - 1].into(),
        });
        update_projection(&mut source.b);
        let interpreted = reading(
            Link::ExplicitInference,
            Role::OriginatingPremise,
            Role::InferredConclusion,
            &source,
        );
        let (request, _) = classified(source, &interpreted);
        let response =
            serde_json::to_vec(&json!({"reading":Frame::scripted(&interpreted)})).unwrap();
        let independent = verifier_wire::decode_reading(&response, &request).unwrap();
        assert_eq!(independent.b.context, vec![0]);
        assert_eq!(independent, interpreted);
        assert_eq!(
            verifier_wire::combine_reading(independent.clone(), None, &request),
            Err(Failure::InvalidAssessment)
        );

        let mut proof = provider_reply(&request, &independent)["assessment"]["proof"].clone();
        proof["reading_applicability"] = json!("satisfied");
        proof["reviewed_a_context"] = json!([]);
        for (reviewed, expected) in [
            (json!([]), (Status::Suggested, Reason::AmbiguousPrimary)),
            (json!([0]), (Status::Verified, Reason::Grounded)),
        ] {
            proof["reviewed_b_context"] = reviewed.clone();
            let bytes = serde_json::to_vec(&proof).unwrap();
            let (combined, diagnostics) =
                verifier_wire::combine_reading(independent.clone(), Some(&bytes), &request)
                    .unwrap();
            let diagnostics = diagnostics.unwrap();
            assert!(diagnostics.a_context_complete);
            assert_eq!(diagnostics.b_context_complete, reviewed == json!([0]));
            assert_eq!(diagnostics.applicability, Finding::Satisfied);
            assert!(!diagnostics.other_competitor_unresolved);
            assert_eq!(
                verify(&request, serde_json::from_slice(&combined).unwrap()),
                Ok(expected)
            );
        }
    }

    #[test]
    #[ignore = "offline SCR replay from exact saved v6 source snapshots"]
    fn replay_standing_scr_sources() {
        let path = std::env::var_os("ARTHUR_CG2_STANDING_V6_REPLAY_EVENTS").unwrap();
        let bytes = fs::read(path).unwrap();
        assert_eq!(
            crate::graph_v2::benchmark::digest(&bytes),
            "cffb62e10918c23de4eafefff6a2db6a6363a9fa1ef2eef10fcb79edd7816ff5"
        );
        let events: Vec<Value> = std::str::from_utf8(&bytes)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        use Link::*;
        use RelationKind as K;
        use Role::*;
        for (id, link, a, b, kind, direction) in [
            (
                "17",
                ActionForbiddenWithoutCondition,
                GovernedAction,
                RequiredCondition,
                K::DependsOn,
                Direction::AToB,
            ),
            (
                "26",
                ExplicitInference,
                OriginatingPremise,
                InferredConclusion,
                K::DerivedFrom,
                Direction::BToA,
            ),
            (
                "41",
                ObservationBearsOnSeparateProposition,
                ObservedEvidence,
                SupportedProposition,
                K::Supports,
                Direction::AToB,
            ),
            (
                "bg-en-support",
                ObservationBearsOnSeparateProposition,
                ObservedEvidence,
                SupportedProposition,
                K::Supports,
                Direction::AToB,
            ),
            (
                "bg-report-extension",
                SamePropositionRefined,
                RefinedProposition,
                BaseProposition,
                K::Extends,
                Direction::AToB,
            ),
            (
                "en-ambiguous",
                SamePropositionRefined,
                RefinedProposition,
                BaseProposition,
                K::Extends,
                Direction::AToB,
            ),
        ] {
            let edge = &events
                .iter()
                .find(|event| event["state"] == "decision" && event["case"] == id)
                .unwrap()["edge"];
            let saved: Observation = serde_json::from_value(edge["observation"].clone()).unwrap();
            let interpreted = reading(link, a, b, &saved.input);
            let (request, label) = classified(saved.input, &interpreted);
            assert_eq!(label, Label::Relation { kind, direction }, "{id}");
            let expected = if id == "en-ambiguous" {
                (Status::Suggested, Reason::AmbiguousPrimary)
            } else {
                (Status::Verified, Reason::Grounded)
            };
            assert_eq!(
                verify(&request, provider_reply(&request, &interpreted)),
                Ok(expected),
                "{id}"
            );
        }
    }
}

#[test]
fn graph_held_out_report_paraphrase_retains_subject_modality_direction_and_rival_gates() {
    let a = (
        "The coastal survey report logged four of nine samples above the limit.",
        "logged",
    );
    let b = (
        "Докладът от крайбрежното изследване показва проби над границата.",
        "показва",
    );
    let (r, mut proof) = request_and_answer(input(a, b), RelationKind::Extends, Direction::AToB);
    assert_eq!(
        adjudicate(&r, &proof),
        Ok((Status::Verified, Reason::Grounded))
    );
    proof.proof.as_mut().unwrap().subject =
        crate::graph_v2::semantic_contract::SubjectLink::Unlinked;
    assert_eq!(
        adjudicate(&r, &proof),
        Ok((Status::Suggested, Reason::AmbiguousPrimary))
    );
    let (r, mut proof) = request_and_answer(input(a, b), RelationKind::Extends, Direction::AToB);
    proof.proof.as_mut().unwrap().source = Some(classification::Side::B);
    assert_ne!(
        adjudicate(&r, &proof),
        Ok((Status::Verified, Reason::Grounded))
    );
    let (r, mut proof) = request_and_answer(input(a, b), RelationKind::Extends, Direction::AToB);
    proof.proof.as_mut().unwrap().b_modality = crate::graph_v2::claims::Modality::Desire;
    assert_ne!(
        adjudicate(&r, &proof),
        Ok((Status::Verified, Reason::Grounded))
    );
}
