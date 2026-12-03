//! Policy 11: relation endpoints must establish the selected propositions,
//! not another assertion borrowed from a title, context, or compound anchor.
use super::{
    claims::{Field, Modality, Span},
    classification::Input,
    ontology::{Direction, RelationKind},
    semantic_contract::{words, Finding},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropositionRole {
    Proposition,
    GoverningRule,
    ScopeOnly,
    Explanation,
    Observation,
    Unresolved,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FocusEndpoint {
    pub predicate: Span,
    pub role: PropositionRole,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FocusProof {
    pub a: FocusEndpoint,
    pub b: FocusEndpoint,
    pub same_action: Finding,
    pub compatible_scope: Finding,
    pub compatible_conditions: Finding,
    pub compatible_time: Finding,
    pub displacement: Option<Span>,
}

fn content(text: &str) -> Vec<String> {
    words(text)
        .into_iter()
        .filter(|w| {
            ![
                "a",
                "an",
                "the",
                "to",
                "is",
                "are",
                "be",
                "not",
                "must",
                "should",
                "shall",
                "do",
                "does",
                "did",
                "would",
                "will",
                "have",
                "has",
                "had",
                "cannot",
                "can",
                "may",
                "не",
                "трябва",
                "да",
                "се",
                "е",
                "са",
            ]
            .contains(&w.as_str())
        })
        .collect()
}
fn bound(endpoint: &FocusEndpoint, source: &super::classification::ClaimSource) -> bool {
    let span = &endpoint.predicate;
    let selected = content(&source.claim.predicate);
    let cited = content(&span.quote);
    let mut allowed = selected.clone();
    allowed.extend(content(&source.claim.subject));
    if let Some(value) = &source.claim.value {
        allowed.extend(content(value));
    }
    for q in &source.claim.quantifiers {
        allowed.extend(content(&q.quote));
    }
    span.field == Field::Body
        && span.validate(&source.snapshot).is_ok()
        && source.claim.anchors.iter().any(|s| s.covers(span))
        && !span
            .quote
            .chars()
            .any(|c| matches!(c, '.' | ';' | ',' | '!' | '?' | '\n'))
        && cited.iter().all(|w| allowed.contains(w))
        && !cited.is_empty()
        && !selected.is_empty()
        && selected.iter().all(|w| cited.contains(w))
}
fn governing(source: &super::classification::ClaimSource, endpoint: &FocusEndpoint) -> bool {
    let claim = &source.claim;
    if matches!(
        claim.modality,
        Modality::Requirement | Modality::Prohibition | Modality::Plan
    ) {
        return true;
    }
    // Historical rules may be facts, but their governing operator/quantifier
    // must belong to this selected predicate's assertion clause, not context
    // or a neighboring action inside an oversized compound anchor.
    let p = &endpoint.predicate;
    let Some(anchor) = claim
        .anchors
        .iter()
        .find(|s| s.field == Field::Body && s.covers(p))
    else {
        return false;
    };
    let Some(before) = source.snapshot.body.get(anchor.start_utf8..p.start_utf8) else {
        return false;
    };
    let Some(after) = source.snapshot.body.get(p.end_utf8..anchor.end_utf8) else {
        return false;
    };
    let boundary = |c: char| matches!(c, '.' | ';' | ',' | '!' | '?' | '\n');
    let left = before
        .rfind(boundary)
        .map_or(anchor.start_utf8, |i| anchor.start_utf8 + i + 1);
    let right = after
        .find(boundary)
        .map_or(anchor.end_utf8, |i| p.end_utf8 + i);
    let Some(clause) = source.snapshot.body.get(left..right) else {
        return false;
    };
    claim.quantifiers.iter().any(|q| {
        q.field == Field::Body && q.start_utf8 >= left && q.end_utf8 <= right && anchor.covers(q)
    }) || words(clause).iter().any(|w| {
        [
            "must",
            "shall",
            "should",
            "required",
            "requires",
            "require",
            "трябва",
            "задължително",
            "изисква",
        ]
        .contains(&w.as_str())
    })
}

pub fn required(kind: RelationKind) -> bool {
    matches!(kind, RelationKind::Contradicts | RelationKind::Supersedes)
}
pub fn diagnostics(
    input: &Input,
    kind: RelationKind,
    direction: Direction,
    proof: Option<&FocusProof>,
) -> Vec<&'static str> {
    if !required(kind) {
        return vec![];
    }
    let Some(p) = proof else {
        return vec!["selected_proposition_proof_missing"];
    };
    let mut out = Vec::new();
    if !bound(&p.a, &input.a) || !bound(&p.b, &input.b) {
        out.push("selected_predicate_not_source_bound");
    }
    if [
        p.compatible_scope,
        p.compatible_conditions,
        p.compatible_time,
    ]
    .iter()
    .any(|x| *x != Finding::Satisfied)
    {
        out.push("selected_proposition_scope_not_established");
    }
    if kind == RelationKind::Contradicts {
        if !matches!(
            p.a.role,
            PropositionRole::Proposition | PropositionRole::GoverningRule
        ) || !matches!(
            p.b.role,
            PropositionRole::Proposition | PropositionRole::GoverningRule
        ) {
            out.push("contradiction_endpoint_not_proposition");
        }
        // A shared topic cannot prove identical actions. This conservative gate
        // does not guess translation equivalence: unaligned predicates stay open.
        let a = content(&p.a.predicate.quote);
        let b = content(&p.b.predicate.quote);
        if p.same_action != Finding::Satisfied || a != b || a.is_empty() {
            out.push("contradiction_action_identity_not_established");
        }
        if let (Some(a), Some(b)) = (&input.a.claim.value, &input.b.claim.value) {
            if content(a) != content(b) {
                out.push("contradiction_object_identity_not_established");
            }
        }
        if input.a.claim.polarity == input.b.claim.polarity
            && !matches!(
                (input.a.claim.modality, input.b.claim.modality),
                (Modality::Requirement, Modality::Prohibition)
                    | (Modality::Prohibition, Modality::Requirement)
            )
        {
            out.push("contradiction_opposite_commitments_not_established");
        }
    } else {
        if p.a.role != PropositionRole::GoverningRule
            || p.b.role != PropositionRole::GoverningRule
            || !governing(&input.a, &p.a)
            || !governing(&input.b, &p.b)
        {
            out.push("supersession_endpoint_not_governing_rule");
        }
        let source = if direction == Direction::AToB {
            &input.a
        } else {
            &input.b
        };
        if !p.displacement.as_ref().is_some_and(|s| {
            s.field == Field::Body
                && s.validate(&source.snapshot).is_ok()
                && words(&s.quote).iter().any(|w| {
                    [
                        "replaces",
                        "replace",
                        "replaced",
                        "supersedes",
                        "supersede",
                        "superseded",
                        "отменя",
                        "заменя",
                        "замества",
                    ]
                    .contains(&w.as_str())
                })
        }) {
            out.push("explicit_displacement_not_source_bound");
        }
    }
    out
}
