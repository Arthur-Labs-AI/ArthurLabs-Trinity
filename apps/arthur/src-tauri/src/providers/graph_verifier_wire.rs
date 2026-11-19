//! Strict independent adjudication for the isolated live adapter.
use super::*;
use crate::graph_v2::{
    claims::Modality,
    classification::{anchor, decode_wire_error, required_nullable, AnchorRef, Side},
    decision::EvidenceRole,
    semantic_contract::{rivals, Basis, RivalFinding, RivalReason, SemanticProof, SubjectLink},
    verification::{Assessment, ClaimRole, Contrast, Finding, Request, RoleAssessment},
};

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    anchor: AnchorRef,
    role: EvidenceRole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndependentAnswer {
    outcome: crate::graph_v2::classification::Outcome,
    #[serde(deserialize_with = "required_nullable")]
    kind: Option<RelationKind>,
    #[serde(deserialize_with = "required_nullable")]
    direction: Option<Direction>,
    applicability: Finding,
    roles: RoleAssessment,
    #[serde(deserialize_with = "required_nullable")]
    proof: Option<WireProof>,
    evidence: Vec<Citation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireRival {
    reason: RivalReason,
    a_evidence: usize,
    b_evidence: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RivalSlots {
    duplicates: Option<WireRival>,
    extends: Option<WireRival>,
    depends_on: Option<WireRival>,
    contradicts: Option<WireRival>,
    derived_from: Option<WireRival>,
    supersedes: Option<WireRival>,
    supports: Option<WireRival>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireProof {
    #[serde(deserialize_with = "required_nullable")]
    source: Option<Side>,
    a_modality: Modality,
    b_modality: Modality,
    conditions: Finding,
    subject: SubjectLink,
    basis: Basis,
    rivals: RivalSlots,
    other_competitor_unresolved: bool,
}

impl WireProof {
    fn normalized(self) -> SemanticProof {
        let rivals = [
            self.rivals.duplicates,
            self.rivals.extends,
            self.rivals.depends_on,
            self.rivals.contradicts,
            self.rivals.derived_from,
            self.rivals.supersedes,
            self.rivals.supports,
        ];
        SemanticProof {
            source: self.source,
            a_modality: self.a_modality,
            b_modality: self.b_modality,
            conditions: self.conditions,
            subject: self.subject,
            basis: self.basis,
            rivals: RelationKind::ALL
                .into_iter()
                .zip(rivals)
                .filter_map(|(kind, rival)| {
                    rival.map(|rival| RivalFinding {
                        kind,
                        reason: rival.reason,
                        a_evidence: rival.a_evidence,
                        b_evidence: rival.b_evidence,
                    })
                })
                .collect(),
        }
    }
}

#[cfg(test)]
pub(super) fn fixture_proof(proof: &SemanticProof) -> Value {
    let mut wire = serde_json::to_value(proof).unwrap();
    let keyed: serde_json::Map<String,Value> = proof.rivals.iter().map(|rival| {
        let key = serde_json::to_value(rival.kind).unwrap().as_str().unwrap().to_owned();
        (key,json!({"reason":rival.reason,"a_evidence":rival.a_evidence,"b_evidence":rival.b_evidence}))
    }).collect();
    wire["rivals"] = Value::Object(keyed);
    wire["other_competitor_unresolved"] = Value::Bool(false);
    wire
}

pub(super) fn schema() -> Value {
    let finding = en(&[Finding::Satisfied, Finding::Failed, Finding::Uncertain]);
    let anchor = object(json!({
        "side":en(&["a","b"]),"context":{"type":"boolean"},"index":{"type":"integer"}
    }));
    let proof = object(json!({"anchor":anchor,"role":en(&[
        EvidenceRole::Assertion, EvidenceRole::Context, EvidenceRole::Premise, EvidenceRole::Replacement
    ])}));
    let modalities = en(&[
        Modality::Fact,
        Modality::Assertion,
        Modality::Plan,
        Modality::Desire,
        Modality::Requirement,
        Modality::Prohibition,
        Modality::Possibility,
        Modality::Question,
        Modality::Hypothesis,
    ]);
    // Each group fixes the required rival fields and their allowed
    // discriminants. The native checker ties the group to the selected basis.
    let groups =
        RelationKind::ALL.map(|kind| {
            let keyed = rivals(kind).iter().map(|&rival| {
            let key = serde_json::to_value(rival).unwrap().as_str().unwrap().to_owned();
            (key,object(json!({
                "reason":en(&[RivalReason::exclusion(kind,rival),RivalReason::Unresolved]),
                "a_evidence":{"type":"integer"},"b_evidence":{"type":"integer"}
            })))
        }).collect::<serde_json::Map<_,_>>();
            object(Value::Object(keyed))
        });
    let semantic_proof = object(json!({
        "source":nullable(en(&["a","b"])),"a_modality":modalities,"b_modality":modalities,
        "conditions":finding,"subject":en(&SubjectLink::ALL),"basis":en(&Basis::ALL),
        "rivals":{"anyOf":groups},"other_competitor_unresolved":{"type":"boolean"}
    }));
    object(json!({
        "outcome":en(&["relation","no_relation","uncertain"]),
        "kind":nullable(en(&RelationKind::ALL)),
        "direction":nullable(en(&[Direction::Symmetric,Direction::AToB,Direction::BToA])),
        "applicability":finding,"evidence":arr(proof),"proof":nullable(semantic_proof),
        "roles":object(json!({"a":en(&ClaimRole::ALL),"b":en(&ClaimRole::ALL),"contrast":en(&Contrast::ALL)}))
    }))
}

pub(super) fn body(descriptor: &Descriptor, request: &Request) -> Value {
    let input = &request.observation.input;
    let rubrics = RelationKind::ALL.map(|kind| json!({
        "kind":kind,"rule":verification::rubric(kind),
        "rivals":rivals(kind).iter().map(|&rival|
            json!({"kind":rival,"exclusion_if_applicable":RivalReason::exclusion(kind,rival)})).collect::<Vec<_>>()
    }));
    // No proposal, classifier confidence, prior model decisions, requested
    // direction, per-proposal rubric, or echo IDs enter the adjudication.
    let source_data = |side, source: &crate::graph_v2::classification::ClaimSource| {
        let citations = [
            (&source.claim.anchors, false),
            (&source.claim.context, true),
        ]
        .into_iter()
        .flat_map(|(spans, context)| {
            spans.iter().enumerate().map(move |(index,span)|
                json!({"anchor":{"side":side,"context":context,"index":index},"span":span}))
        })
        .collect::<Vec<_>>();
        json!({"title":source.snapshot.title,"body":source.snapshot.body,
            "claim":source.claim,"citations":citations})
    };
    let data = json!({
        "a":source_data("a",&input.a), "b":source_data("b",&input.b), "rubrics":rubrics
    });
    structured_body(
        descriptor,
        verification::SYSTEM_INSTRUCTIONS,
        &data.to_string(),
        "cg2_independent_assessment",
        schema(),
    )
}

pub(super) fn sanitized_selection(bytes: &[u8]) -> Option<Value> {
    let reply: IndependentAnswer = serde_json::from_slice(bytes).ok()?;
    let unresolved = reply
        .proof
        .as_ref()
        .is_some_and(|proof| proof.other_competitor_unresolved);
    let proof = reply.proof.map(WireProof::normalized);
    Some(
        json!({"outcome":reply.outcome,"kind":reply.kind,"direction":reply.direction,
        "applicability":reply.applicability,"roles":reply.roles,"proof":proof,
        "other_competitor_unresolved":unresolved,"citation_references":reply.evidence}),
    )
}

pub(super) fn normalize(bytes: &[u8], request: &Request) -> Result<Vec<u8>, Failure> {
    use crate::graph_v2::classification::Outcome;
    if bytes.len() > 128 * 1024 {
        return Err(Failure::InvalidSchema);
    }
    let wire: IndependentAnswer =
        serde_json::from_slice(bytes).map_err(|error| decode_wire_error(&error))?;
    let observation = &request.observation;
    let (kind, direction, _) =
        verification::proposal(observation).ok_or(Failure::InvalidAssessment)?;
    let independent = match (wire.outcome, wire.kind, wire.direction) {
        (Outcome::Relation, Some(kind), Some(direction)) => {
            kind.endpoints(
                direction,
                &observation.input.pair.a.0,
                &observation.input.pair.b.0,
            )
            .map_err(|_| Failure::InvalidAssessment)?;
            Some(Label::Relation { kind, direction })
        }
        (Outcome::NoRelation, None, None) => Some(Label::NO_RELATION),
        (Outcome::Uncertain, None, None) => None,
        _ => return Err(Failure::InvalidAssessment),
    };

    let mut evidence = Vec::new();
    if wire.evidence.len() > 128 {
        return Err(Failure::InvalidSpan);
    }
    for citation in wire.evidence {
        if citation.anchor.context != (citation.role == EvidenceRole::Context) {
            return Err(Failure::CitationRoleMismatch);
        }
        let mut item =
            anchor(&observation.input, &citation.anchor).map_err(|_| Failure::InvalidSpan)?;
        item.role = citation.role;
        evidence.push(item);
    }

    let proposed = Label::Relation { kind, direction };
    let additional_unresolved = wire
        .proof
        .as_ref()
        .is_some_and(|proof| proof.other_competitor_unresolved);
    let proof = wire.proof.map(WireProof::normalized);
    let unresolved = additional_unresolved
        || wire.roles.contrast == Contrast::Ambiguous
        || proof.as_ref().is_some_and(|proof| {
            proof
                .rivals
                .iter()
                .any(|rival| rival.reason == RivalReason::Unresolved)
        });
    let (predicate, primary, reason) = match (independent, wire.applicability) {
        (_, _) if unresolved => (
            Finding::Uncertain,
            Finding::Uncertain,
            Reason::AmbiguousPrimary,
        ),
        (None, _) => (
            Finding::Uncertain,
            Finding::Uncertain,
            Reason::InsufficientEvidence,
        ),
        (_, Finding::Uncertain) => (
            Finding::Uncertain,
            Finding::Uncertain,
            Reason::InsufficientEvidence,
        ),
        (_, Finding::Failed) => (
            Finding::Uncertain,
            Finding::Uncertain,
            Reason::ApplicabilityMismatch,
        ),
        (Some(label), Finding::Satisfied) if label == proposed => {
            (Finding::Satisfied, Finding::Satisfied, Reason::Grounded)
        }
        (Some(_), Finding::Satisfied) => {
            (Finding::Failed, Finding::Failed, Reason::PredicateFailed)
        }
    };
    let candidate = Assessment {
        attempt: request.attempt.clone(),
        kind,
        direction,
        predicate,
        applicability: wire.applicability,
        primary,
        independent,
        roles: Some(wire.roles),
        proof,
        evidence,
        reason,
    };
    let bytes = serde_json::to_vec(&candidate).map_err(|_| Failure::InvalidSchema)?;
    // Validate and normalize using exactly the same native contract as storage.
    let (_, checked) = verification::assess(request, &bytes).map_err(|reason| match reason {
        Reason::InvalidEvidence => Failure::InvalidCitation,
        Reason::CitationRoleMismatch => Failure::CitationRoleMismatch,
        Reason::CitationSourceMismatch => Failure::CitationSourceMismatch,
        Reason::InvalidSpan => Failure::InvalidSpan,
        Reason::MissingEvidence => Failure::MissingEvidence,
        Reason::InvalidJson => Failure::InvalidJson,
        Reason::InvalidSchema => Failure::InvalidSchema,
        _ => Failure::InvalidAssessment,
    })?;
    serde_json::to_vec(&checked).map_err(|_| Failure::InvalidSchema)
}

#[test]
fn proof_schema_requires_all_rivals_with_an_explicit_unresolved_choice() {
    let schema = schema();
    let groups = schema["properties"]["proof"]["anyOf"][0]["properties"]["rivals"]["anyOf"]
        .as_array()
        .unwrap();
    assert_eq!(groups.len(), 7);
    for (kind, nested) in RelationKind::ALL.into_iter().zip(groups) {
        let actual: BTreeSet<_> = nested["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect();
        let expected: BTreeSet<_> = rivals(kind)
            .iter()
            .map(|&rival| {
                serde_json::to_value(rival)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(nested["additionalProperties"], false);
        for name in actual {
            let reasons = nested["properties"][name]["properties"]["reason"]["enum"]
                .as_array()
                .unwrap();
            assert_eq!(reasons.len(), 2);
            assert!(reasons.contains(&json!("unresolved")));
        }
    }
}
