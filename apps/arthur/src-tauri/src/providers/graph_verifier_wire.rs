//! Strict independent adjudication for the isolated live adapter.
use super::*;
use crate::graph_v2::{
    classification::{anchor, decode_wire_error, required_nullable, AnchorRef},
    decision::EvidenceRole,
    verification::{Assessment, ClaimRole, Contrast, Finding, Request, RoleAssessment},
};

#[derive(Deserialize)]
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
    evidence: Vec<Citation>,
}

pub(super) fn schema() -> Value {
    let finding = en(&[Finding::Satisfied, Finding::Failed, Finding::Uncertain]);
    let anchor = object(json!({
        "side":en(&["a","b"]),"context":{"type":"boolean"},"index":{"type":"integer"}
    }));
    let proof = object(json!({"anchor":anchor,"role":en(&[
        EvidenceRole::Assertion, EvidenceRole::Context, EvidenceRole::Premise, EvidenceRole::Replacement
    ])}));
    object(json!({
        "outcome":en(&["relation","no_relation","uncertain"]),
        "kind":nullable(en(&RelationKind::ALL)),
        "direction":nullable(en(&[Direction::Symmetric,Direction::AToB,Direction::BToA])),
        "applicability":finding,"evidence":arr(proof),
        "roles":object(json!({"a":en(&ClaimRole::ALL),"b":en(&ClaimRole::ALL),"contrast":en(&Contrast::ALL)}))
    }))
}

pub(super) fn body(descriptor: &Descriptor, request: &Request) -> Value {
    let input = &request.observation.input;
    let rubrics = RelationKind::ALL.map(|kind| (kind, verification::rubric(kind)));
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
    Some(
        json!({"outcome":reply.outcome,"kind":reply.kind,"direction":reply.direction,
        "applicability":reply.applicability,"roles":reply.roles}),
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
    let (predicate, primary, reason) = match (independent, wire.applicability) {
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
