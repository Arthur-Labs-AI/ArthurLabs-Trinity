use super::*;
use crate::graph_v2::{
    classification::{self, ClaimSource, Observation},
    decision::EvidenceRole,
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
        attempt: request.attempt.clone(),
        kind,
        direction,
        predicate: Finding::Satisfied,
        applicability: Finding::Satisfied,
        primary: Finding::Satisfied,
        independent: Some(label),
        roles: Some(RoleAssessment::fixture(kind, direction)),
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

#[test]
fn negated_necessary_conditions_hold_negatives_for_review_without_fabricating_edges() {
    for (a,b,requires_review) in [
        (("Only if an active temperature probe is present may cooling start.", "may start"),
         ("An active temperature probe is present.", "is present"), true),
        (("The press does not start without a closed safety guard.","does not start"),
         ("A closed safety guard is in place.","is in place"),true),
        (("Помпата не тръгва без поставен предпазен капак.","не тръгва"),
         ("Предпазен капак е поставен.","е поставен"),true),
        (("Cooling starts only if an active temperature probe is present.","starts"),
         ("An active temperature probe is present.","is present"),true),
        (("Cooling starts if an active temperature probe is present, or when the manual switch is pressed.","starts"),
         ("An active temperature probe is present.","is present"),false),
        (("Помпата може да работи без предпазен капак.","може да работи"),
         ("Предпазен капак е поставен.","е поставен"),false),
        (("The press does not start without a closed safety guard.","does not start"),
         ("A humidity reading is available.","is available"),false),
    ] {
        let input = input(a,b);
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
    "applicability":"satisfied","roles":expected.roles,
    "evidence":[
        {"anchor":{"side":"a","context":false,"index":0},"role":"premise"},
        {"anchor":{"side":"b","context":false,"index":0},"role":"assertion"},
        {"anchor":{"side":"b","context":true,"index":0},"role":"context"}
    ]});
    let parse =
        |wire: &Value| verifier_wire::normalize(&serde_json::to_vec(wire).unwrap(), &request);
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
    assessment.roles = Some(RoleAssessment::fixture(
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
    "applicability":"satisfied","roles":expected.roles,
    "evidence":[
        {"anchor":{"side":"a","context":false,"index":0},"role":"premise"},
        {"anchor":{"side":"b","context":false,"index":0},"role":"assertion"},
        {"anchor":{"side":"b","context":true,"index":0},"role":"context"}
    ]});
    let valid = verifier_wire::normalize(&serde_json::to_vec(&wire).unwrap(), &request).unwrap();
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
