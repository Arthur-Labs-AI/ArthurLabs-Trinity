//! Relation-specific semantic findings. Model findings do not substitute for
//! current, revision-bound citations or deterministic consistency checks.
use super::{
    claims::{Claim, ConditionKind, Modality, Polarity},
    classification::{Input, Side},
    decision::{Evidence, EvidenceRole},
    ontology::{Direction, RelationKind},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    Satisfied,
    Failed,
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubjectLink {
    SameReferent,
    ExplicitlyLinked,
    Unlinked,
    Uncertain,
}
impl SubjectLink {
    pub const ALL: [Self; 4] = [
        Self::SameReferent,
        Self::ExplicitlyLinked,
        Self::Unlinked,
        Self::Uncertain,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    EquivalentCommitments,
    SamePropositionRefined,
    NecessaryPrecondition,
    CannotBothHold,
    ExplicitInferenceLineage,
    SubstantiveInferenceLineage,
    ExplicitDisplacement,
    RelevantIndependentEvidence,
}
impl Basis {
    pub const ALL: [Self; 8] = [
        Self::EquivalentCommitments,
        Self::SamePropositionRefined,
        Self::NecessaryPrecondition,
        Self::CannotBothHold,
        Self::ExplicitInferenceLineage,
        Self::SubstantiveInferenceLineage,
        Self::ExplicitDisplacement,
        Self::RelevantIndependentEvidence,
    ];
    pub(crate) fn proves(self, kind: RelationKind) -> bool {
        use Basis::*;
        use RelationKind::*;
        matches!(
            (kind, self),
            (Duplicates, EquivalentCommitments)
                | (Extends, SamePropositionRefined)
                | (DependsOn, NecessaryPrecondition)
                | (Contradicts, CannotBothHold)
                | (
                    DerivedFrom,
                    ExplicitInferenceLineage | SubstantiveInferenceLineage
                )
                | (Supersedes, ExplicitDisplacement)
                | (Supports, RelevantIndependentEvidence)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RivalReason {
    DifferentCommitment,
    SeparateProposition,
    CanHoldWithoutTarget,
    CanBothHold,
    NoInferenceLineage,
    NoDisplacement,
    NoIndependentJustification,
    InferenceLineageEstablishesPrimary,
    Unresolved,
}
impl RivalReason {
    pub const ALL: [Self; 9] = [
        Self::DifferentCommitment,
        Self::SeparateProposition,
        Self::CanHoldWithoutTarget,
        Self::CanBothHold,
        Self::NoInferenceLineage,
        Self::NoDisplacement,
        Self::NoIndependentJustification,
        Self::InferenceLineageEstablishesPrimary,
        Self::Unresolved,
    ];
    pub fn exclusion(primary: RelationKind, kind: RelationKind) -> Self {
        use RelationKind::*;
        match kind {
            Duplicates => Self::DifferentCommitment,
            Extends => Self::SeparateProposition,
            DependsOn => Self::CanHoldWithoutTarget,
            Contradicts => Self::CanBothHold,
            DerivedFrom => Self::NoInferenceLineage,
            Supersedes => Self::NoDisplacement,
            Supports if primary == DerivedFrom => Self::InferenceLineageEstablishesPrimary,
            Supports => Self::NoIndependentJustification,
        }
    }
}

pub fn rivals(kind: RelationKind) -> &'static [RelationKind] {
    use RelationKind::*;
    match kind {
        Duplicates => &[Extends, Supports],
        Extends => &[Duplicates, Supports, DerivedFrom],
        DependsOn => &[Supports, DerivedFrom],
        Contradicts => &[Supersedes],
        DerivedFrom => &[Supports, DependsOn, Duplicates],
        Supersedes => &[Contradicts, Extends],
        Supports => &[Extends, DerivedFrom, DependsOn],
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RivalFinding {
    pub kind: RelationKind,
    pub reason: RivalReason,
    pub a_evidence: usize,
    pub b_evidence: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticProof {
    #[serde(deserialize_with = "super::classification::required_nullable")]
    pub source: Option<Side>,
    pub a_modality: Modality,
    pub b_modality: Modality,
    pub conditions: Finding,
    pub subject: SubjectLink,
    pub basis: Basis,
    pub rivals: Vec<RivalFinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<super::proposition_contract::FocusProof>,
}

fn source_side(direction: Direction) -> Option<Side> {
    match direction {
        Direction::AToB => Some(Side::A),
        Direction::BToA => Some(Side::B),
        Direction::Symmetric => None,
    }
}

impl SemanticProof {
    pub fn confirms(
        &self,
        input: &Input,
        kind: RelationKind,
        direction: Direction,
        evidence: &[Evidence],
    ) -> bool {
        if self.source != source_side(direction)
            || self.a_modality != input.a.claim.modality
            || self.b_modality != input.b.claim.modality
            || self.conditions != Finding::Satisfied
            || !self.basis.proves(kind)
            || matches!(self.subject, SubjectLink::Unlinked | SubjectLink::Uncertain)
            || (kind == RelationKind::Extends && self.subject != SubjectLink::SameReferent)
            || self.rivals.len() >= RelationKind::ALL.len()
        {
            return false;
        }
        let cited_assertion = |index, source: &super::classification::ClaimSource| {
            evidence.get(index).is_some_and(|item: &Evidence| {
                item.claim == source.claim.id
                    && item.role != EvidenceRole::Context
                    && source
                        .claim
                        .anchors
                        .iter()
                        .any(|anchor| anchor.covers(&item.span))
            })
        };
        let mut seen = std::collections::BTreeSet::new();
        self.rivals.iter().all(|rival| {
            rival.kind != kind
                && seen.insert(rival.kind)
                && rival.reason == RivalReason::exclusion(kind, rival.kind)
                && cited_assertion(rival.a_evidence, &input.a)
                && cited_assertion(rival.b_evidence, &input.b)
        }) && rivals(kind).iter().all(|rival| seen.contains(rival))
    }

    #[cfg(test)]
    pub fn fixture(
        input: &Input,
        kind: RelationKind,
        direction: Direction,
        evidence: &[Evidence],
    ) -> Self {
        let basis = Basis::ALL
            .into_iter()
            .find(|basis| basis.proves(kind))
            .unwrap();
        let index = |side: &super::classification::ClaimSource| {
            evidence
                .iter()
                .position(|item| item.claim == side.claim.id && item.role != EvidenceRole::Context)
                .unwrap_or(evidence.len())
        };
        Self {
            focus: None,
            source: source_side(direction),
            a_modality: input.a.claim.modality,
            b_modality: input.b.claim.modality,
            conditions: Finding::Satisfied,
            subject: if kind == RelationKind::Extends {
                SubjectLink::SameReferent
            } else {
                SubjectLink::ExplicitlyLinked
            },
            basis,
            rivals: rivals(kind)
                .iter()
                .map(|&rival| RivalFinding {
                    kind: rival,
                    reason: RivalReason::exclusion(kind, rival),
                    a_evidence: index(&input.a),
                    b_evidence: index(&input.b),
                })
                .collect(),
        }
    }
}

pub(crate) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

pub(crate) fn contains_phrase(text: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty() && text.windows(phrase.len()).any(|window| window == phrase)
}

fn conditions_linked_to<'a>(
    dependent: &'a Claim,
    prerequisite: &Claim,
) -> impl Iterator<Item = ConditionKind> + 'a {
    let references = [words(&prerequisite.subject), words(&prerequisite.statement)];
    let anchored: Vec<_> = references
        .into_iter()
        .filter(|reference| {
            reference.len() >= 2
                && prerequisite
                    .anchors
                    .iter()
                    .any(|span| contains_phrase(&words(&span.quote), reference))
        })
        .collect();
    dependent.conditions.iter().filter_map(move |condition| {
        let clause = words(&condition.source.quote);
        anchored
            .iter()
            .any(|reference| contains_phrase(&clause, reference))
            .then_some(condition.kind)
    })
}

pub fn anchored_prerequisite(dependent: &Claim, prerequisite: &Claim) -> bool {
    let negative =
        dependent.polarity == Polarity::Negative || dependent.modality == Modality::Prohibition;
    conditions_linked_to(dependent, prerequisite)
        .any(|kind| kind == ConditionKind::OnlyWhen || negative && kind == ConditionKind::Unless)
}

pub fn reversed_prerequisite(input: &Input, direction: Direction) -> bool {
    let (source, target) = ordered_claims(input, direction);
    // OnlyWhen supplies the direction for a veto. Unless has a
    // polarity-dependent interpretation, so it can only trigger review.
    let necessary = |a, b| conditions_linked_to(a, b).any(|kind| kind == ConditionKind::OnlyWhen);
    necessary(target, source) && !necessary(source, target)
}

pub fn sufficient_trigger_only(input: &Input, direction: Direction) -> bool {
    let (source, target) = ordered_claims(input, direction);
    !anchored_prerequisite(source, target)
        && conditions_linked_to(source, target).any(|kind| kind == ConditionKind::If)
}

pub fn compatible_refinement(input: &Input, direction: Direction) -> bool {
    let (source, target) = ordered_claims(input, direction);
    let predicate = words(&target.predicate);
    source.modality == target.modality
        && source.polarity == target.polarity
        && source.epistemic_status == target.epistemic_status
        && words(&source.statement) != words(&target.statement)
        && !predicate.is_empty()
        && words(&source.predicate).starts_with(&predicate)
}

pub fn reversed_lineage(input: &Input, direction: Direction) -> bool {
    let (source, target) = ordered_claims(input, direction);
    // A directed inclusion is a veto only. It never supplies an inference or
    // establishes the applicability of a proposal.
    includes_premise(target, source) && !includes_premise(source, target)
}

fn ordered_claims(input: &Input, direction: Direction) -> (&Claim, &Claim) {
    if direction == Direction::AToB {
        (&input.a.claim, &input.b.claim)
    } else {
        (&input.b.claim, &input.a.claim)
    }
}

fn includes_premise(conclusion: &Claim, premise: &Claim) -> bool {
    let statement = words(&premise.statement);
    statement.len() >= 3
        && premise
            .anchors
            .iter()
            .any(|span| contains_phrase(&words(&span.quote), &statement))
        && conclusion
            .context
            .iter()
            .any(|span| contains_phrase(&words(&span.quote), &statement))
}
