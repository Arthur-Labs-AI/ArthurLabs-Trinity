//! Source-grounded readings of a selected P1 claim pair. Readings are model
//! interpretations. The enclosing Input retains their identity and authority.

use serde::{Deserialize, Serialize};

use super::{
    claims::{Claim, RevisionKey},
    classification::{AnchorRef, ClaimSource, Failure, Input, Side},
    ontology::{Direction, Label, RelationKind},
};

#[derive(Serialize)]
pub(crate) struct SourceClaim<'a> {
    revision: &'a RevisionKey,
    projection: &'a Claim,
    source_title: &'a str,
    source_body: &'a str,
}

impl<'a> From<&'a ClaimSource> for SourceClaim<'a> {
    fn from(source: &'a ClaimSource) -> Self {
        Self {
            revision: &source.snapshot.key,
            projection: &source.claim,
            source_title: &source.snapshot.title,
            source_body: &source.snapshot.body,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    EquivalentProposition,
    IncompatibleProposition,
    RefinedProposition,
    BaseProposition,
    GovernedAction,
    RequiredCondition,
    SufficientTrigger,
    InferredConclusion,
    OriginatingPremise,
    ReplacementRule,
    ReplacedRule,
    ObservedEvidence,
    Rationale,
    SupportedProposition,
    Other,
    Unknown,
    Ambiguous,
}

impl Role {
    fn unresolved(self) -> bool {
        matches!(self, Self::Unknown | Self::Ambiguous)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    EquivalentCommitments,
    IncompatibleCommitments,
    SamePropositionRefined,
    ActionForbiddenWithoutCondition,
    ActionRequiresCondition,
    ConditionSufficientOnly,
    ExplicitInference,
    SubstantiveInference,
    ExplicitReplacement,
    ObservationBearsOnSeparateProposition,
    RationaleBearsOnSeparateProposition,
    Distinct,
    Unresolved,
}

impl Link {
    pub(crate) const ALL: [Self; 13] = [
        Self::EquivalentCommitments,
        Self::IncompatibleCommitments,
        Self::SamePropositionRefined,
        Self::ActionForbiddenWithoutCondition,
        Self::ActionRequiresCondition,
        Self::ConditionSufficientOnly,
        Self::ExplicitInference,
        Self::SubstantiveInference,
        Self::ExplicitReplacement,
        Self::ObservationBearsOnSeparateProposition,
        Self::RationaleBearsOnSeparateProposition,
        Self::Distinct,
        Self::Unresolved,
    ];

    fn positive(self) -> Option<(RelationKind, Role, Role)> {
        use Link::*;
        use RelationKind as Kind;
        use Role::*;
        Some(match self {
            EquivalentCommitments => (
                Kind::Duplicates,
                EquivalentProposition,
                EquivalentProposition,
            ),
            IncompatibleCommitments => (
                Kind::Contradicts,
                IncompatibleProposition,
                IncompatibleProposition,
            ),
            SamePropositionRefined => (Kind::Extends, RefinedProposition, BaseProposition),
            ActionForbiddenWithoutCondition | ActionRequiresCondition => {
                (Kind::DependsOn, GovernedAction, RequiredCondition)
            }
            ExplicitInference | SubstantiveInference => {
                (Kind::DerivedFrom, InferredConclusion, OriginatingPremise)
            }
            ExplicitReplacement => (Kind::Supersedes, ReplacementRule, ReplacedRule),
            ObservationBearsOnSeparateProposition => {
                (Kind::Supports, ObservedEvidence, SupportedProposition)
            }
            RationaleBearsOnSeparateProposition => {
                (Kind::Supports, Rationale, SupportedProposition)
            }
            ConditionSufficientOnly | Distinct | Unresolved => return None,
        })
    }

    pub(crate) fn reference_role(self) -> Option<Role> {
        match self {
            Link::ExplicitInference | Link::SubstantiveInference => Some(Role::OriginatingPremise),
            Link::ConditionSufficientOnly => Some(Role::SufficientTrigger),
            _ => self
                .positive()
                .and_then(|(kind, source, _)| (!kind.symmetric()).then_some(source)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Applicable,
    Incompatible,
    Unresolved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub role: Role,
    pub assertion: usize,
    pub additional_assertions: Vec<usize>,
    pub context: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub a: Endpoint,
    pub b: Endpoint,
    pub link: Link,
    pub scope: Scope,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Frame {
    pub link: Link,
    pub scope: Scope,
    #[serde(deserialize_with = "super::classification::required_nullable")]
    pub reference_side: Option<Side>,
    pub a: AssertionSlots,
    pub b: AssertionSlots,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssertionSlots {
    pub assertion: usize,
    pub additional_assertions: Vec<usize>,
}

impl Frame {
    #[cfg(test)]
    pub(crate) fn scripted(reading: &Reading) -> Self {
        let slots = |endpoint: &Endpoint| AssertionSlots {
            assertion: endpoint.assertion,
            additional_assertions: endpoint.additional_assertions.clone(),
        };
        let reference_side = reading.link.reference_role().map(|role| {
            if reading.a.role == role {
                Side::A
            } else {
                Side::B
            }
        });
        Self {
            link: reading.link,
            scope: reading.scope,
            reference_side,
            a: slots(&reading.a),
            b: slots(&reading.b),
        }
    }

    pub(crate) fn into_reading(self, input: &Input) -> Result<Reading, Failure> {
        let roles = match (self.link.positive(), self.link, self.reference_side) {
            (Some((kind, source, target)), _, None) if kind.symmetric() => (source, target),
            (Some((kind, source, target)), _, Some(side)) if !kind.symmetric() => {
                let reference_is_source = self.link.reference_role() == Some(source);
                if (side == Side::A) == reference_is_source {
                    (source, target)
                } else {
                    (target, source)
                }
            }
            (None, Link::ConditionSufficientOnly, Some(Side::A)) => {
                (Role::SufficientTrigger, Role::GovernedAction)
            }
            (None, Link::ConditionSufficientOnly, Some(Side::B)) => {
                (Role::GovernedAction, Role::SufficientTrigger)
            }
            (None, Link::Distinct, None) => (Role::Other, Role::Other),
            (None, Link::Unresolved, None) => (Role::Ambiguous, Role::Ambiguous),
            _ => return Err(Failure::InvalidAssessment),
        };
        let endpoint = |role, slots: AssertionSlots, source: &ClaimSource| Endpoint {
            role,
            assertion: slots.assertion,
            additional_assertions: slots.additional_assertions,
            // Context is a revision-bound input obligation, independent of the
            // model's optional selection of additional supporting assertions.
            context: (0..source.claim.context.len()).collect(),
        };
        let reading = Reading {
            a: endpoint(roles.0, self.a, &input.a),
            b: endpoint(roles.1, self.b, &input.b),
            link: self.link,
            scope: self.scope,
        };
        reading.label(input)?;
        Ok(reading)
    }
}
impl Reading {
    pub(crate) fn references(&self) -> Vec<AnchorRef> {
        [Side::A, Side::B]
            .into_iter()
            .flat_map(|side| {
                let endpoint = self.endpoint(side);
                std::iter::once(endpoint.assertion)
                    .chain(endpoint.additional_assertions.iter().copied())
                    .map(move |index| AnchorRef {
                        side,
                        context: false,
                        index,
                    })
                    .chain(endpoint.context.iter().map(move |&index| AnchorRef {
                        side,
                        context: true,
                        index,
                    }))
            })
            .collect()
    }

    pub(crate) fn endpoint(&self, side: Side) -> &Endpoint {
        match side {
            Side::A => &self.a,
            Side::B => &self.b,
        }
    }

    pub(crate) fn label(&self, input: &Input) -> Result<Option<Label>, Failure> {
        for (endpoint, source) in [(&self.a, &input.a), (&self.b, &input.b)] {
            if std::iter::once(endpoint.assertion)
                .chain(endpoint.additional_assertions.iter().copied())
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != endpoint.additional_assertions.len() + 1
                || endpoint.assertion >= source.claim.anchors.len()
                || endpoint.additional_assertions.len() + endpoint.context.len() >= 32
                || endpoint
                    .additional_assertions
                    .iter()
                    .any(|&index| index >= source.claim.anchors.len())
                || endpoint
                    .context
                    .iter()
                    .any(|&index| index >= source.claim.context.len())
            {
                return Err(Failure::InvalidCitation);
            }
        }
        if self.scope == Scope::Unresolved || self.a.role.unresolved() || self.b.role.unresolved() {
            return Ok(None);
        }
        let roles = (self.a.role, self.b.role);
        let Some((kind, source, target)) = self.link.positive() else {
            return Ok(match self.link {
                Link::Distinct if roles == (Role::Other, Role::Other) => Some(Label::NO_RELATION),
                _ => None,
            });
        };
        if self.scope != Scope::Applicable {
            return Ok(None);
        }
        let direction = if kind.symmetric() && roles == (source, target) {
            Direction::Symmetric
        } else if !kind.symmetric() && roles == (source, target) {
            Direction::AToB
        } else if !kind.symmetric() && roles == (target, source) {
            Direction::BToA
        } else {
            return Ok(None);
        };
        Ok(Some(Label::Relation { kind, direction }))
    }
}

pub(crate) const READING_INSTRUCTIONS: &str = "Interpret both source sides independently before determining their link. The projection is an extraction hypothesis; the exact assertion and context are authoritative text, and a projected qualifier may be missing. Anchor each side to a zero-based projection assertion. List additional assertion indexes if needed. The full context on each side is mandatory input to the reading. Scope is applicable only if temporal, conditional, subject and modality restrictions allow the link. Preserve negation, quantifiers and attributed speech. Do not invent a stronger commitment. For a governed action, evaluate what happens with the condition absent, keeping scope fixed. If the rule forbids the action in that case, choose action_forbidden_without_condition, even when no actual action or installed condition is reported. A condition that can trigger the outcome without being required is sufficient only. With explicit or substantive inference, label the inferred decision or conclusion and the originating premise; the originating premise can be quoted in the conclusion's context. For observation or rationale, compare the proposition to the event or reason offered as evidence. If the target proposition could still hold if that particular evidence event had not happened, consider independent evidence; then check that the same subject and conditions make it applicable. If both sides describe the same report or proposition, decide whether one actually preserves and refines the other. Use unresolved when materially different readings remain. reference_side identifies the semantic role listed for the selected link in reference_roles. For inference, identify the originating premise, not the conclusion. Use null when the link has no reference role. Do not output an edge direction or a new claim.";
