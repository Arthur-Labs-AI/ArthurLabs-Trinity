//! CGv2.5 Phase 1d: relation tiers and agreement.
//!
//! Related   - embedding similarity between ideas; no typed relation, no AI.
//! Possible  - a proposed typed relation with validated exact source evidence.
//! Agreed    - Possible, and an independent semantic signal is compatible:
//!             Drex labelled one of the *cited* proposition pairs with the same
//!             kind and direction, and every native validation passed.
//!             contradicts, supersedes and depends_on additionally need a
//!             passing independent verifier before they can be Agreed.
//! Confirmed - explicit user acceptance only (`accept_cg25_relation`). No AI
//!             signal, verifier included, ever assigns Confirmed.
//!
//! Agreement is not truth: it is independent signals concurring on the same
//! propositions. Disagreements are kept and shown, never discarded. Without
//! a configured verifier, high-impact kinds stay Possible. No provider is
//! ever added implicitly.

use super::ontology::RelationKind;
use super::reasoner::{DrexVote, Hint, Proposal, Uncertainty};
use serde::{Deserialize, Serialize};

pub const TIERS_VERSION: &str = "cg25.tiers.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Related,
    Possible,
    Agreed,
    Confirmed,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Related => "related",
            Tier::Possible => "possible",
            Tier::Agreed => "agreed",
            Tier::Confirmed => "confirmed",
        }
    }
}

pub fn high_impact(kind: RelationKind) -> bool {
    matches!(
        kind,
        RelationKind::Contradicts | RelationKind::Supersedes | RelationKind::DependsOn
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifierVerdict {
    Supports,
    Refutes,
    Uncertain,
}

/// Independent high-impact verifier. The reasoner never fills this role.
pub trait IndependentVerifier: Send + Sync {
    fn descriptor(&self) -> &super::classification::Descriptor;
    fn verify<'a>(
        &'a self,
        proposal: &'a Proposal,
        source: &'a super::reasoner::Idea,
        target: &'a super::reasoner::Idea,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<VerifierVerdict, super::classification::Failure>,
                > + Send
                + 'a,
        >,
    >;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Agreement {
    pub version: String,
    /// Drex labelled a cited proposition pair with the same kind and direction.
    pub drex_agrees: bool,
    /// Drex labels on cited proposition pairs that differ (kind name or
    /// "no_relation"), shown as disagreement.
    pub drex_disagrees: Vec<String>,
    /// No Drex label exists for any cited proposition pair.
    pub drex_silent: bool,
    pub verifier: Option<VerifierVerdict>,
    pub high_impact: bool,
    /// Why the tier is not higher, for the GUI.
    pub held_by: Option<String>,
}

fn same_orientation(p: &Proposal, focus_is_source_in_proposal: bool, vote: &DrexVote) -> bool {
    match (p.symmetric, vote.focus_is_source) {
        (true, None) => true,
        (false, Some(focus_is_source)) => focus_is_source == focus_is_source_in_proposal,
        _ => false,
    }
}

/// `focus` is the object that was the request focus (hints are oriented to it).
pub fn assess(
    p: &Proposal,
    focus: &str,
    hints: &[Hint],
    verifier: Option<VerifierVerdict>,
) -> (Tier, Agreement) {
    let focus_is_source = p.source.object == focus;
    let (focus_segments, partner_segments) = if focus_is_source {
        (&p.source_segments, &p.target_segments)
    } else {
        (&p.target_segments, &p.source_segments)
    };
    let mut agrees = false;
    let mut disagrees = Vec::new();
    let mut silent = true;
    for h in hints {
        if !(focus_segments.contains(&h.focus_segment)
            && partner_segments.contains(&h.partner_segment))
        {
            continue;
        }
        let Some(vote) = &h.drex else { continue };
        silent = false;
        match vote.kind {
            Some(kind) if kind == p.kind && same_orientation(p, focus_is_source, vote) => {
                agrees = true
            }
            Some(kind) => disagrees.push(super::reasoner::kind_name(kind).to_string()),
            None => disagrees.push("no_relation".into()),
        }
    }
    disagrees.sort();
    disagrees.dedup();
    let impact = high_impact(p.kind);
    let mut held_by = None;
    let tier = if p.uncertainty == Uncertainty::High {
        held_by = Some("reasoner_uncertain".into());
        Tier::Possible
    } else if !agrees {
        held_by = Some(
            if silent {
                "no_independent_signal"
            } else {
                "drex_disagrees"
            }
            .into(),
        );
        Tier::Possible
    } else {
        match verifier {
            Some(VerifierVerdict::Supports) => Tier::Agreed,
            Some(VerifierVerdict::Refutes) => {
                held_by = Some("verifier_refutes".into());
                Tier::Possible
            }
            Some(VerifierVerdict::Uncertain) if impact => {
                held_by = Some("verifier_uncertain".into());
                Tier::Possible
            }
            None if impact => {
                held_by = Some("high_impact_verification_required".into());
                Tier::Possible
            }
            _ => Tier::Agreed,
        }
    };
    (
        tier,
        Agreement {
            version: TIERS_VERSION.into(),
            drex_agrees: agrees,
            drex_disagrees: disagrees,
            drex_silent: silent,
            verifier,
            high_impact: impact,
            held_by,
        },
    )
}

/// Whether a proposal should be sent to the independent verifier at all.
pub fn wants_verifier(p: &Proposal, agreement: &Agreement) -> bool {
    agreement.drex_agrees && p.uncertainty != Uncertainty::High
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_v2::reasoner::tests::{idea, rel, request};
    use crate::graph_v2::reasoner::{validate, WireOutput};
    use serde_json::json;

    fn proposal(kind: &str, direction: &str, subject: &str, action: &str) -> Proposal {
        let req = request(
            idea("f", "F", "Teams must work offline. Drafts sync later."),
            vec![idea(
                "g",
                "G",
                "Teams need permanent internet. Reports are weekly.",
            )],
        );
        let out: WireOutput = serde_json::from_value(json!({"partners":[{"partner":"P1","abstain":"none","relations":[
            rel(kind, direction, (0, "Teams must work offline"), (0, "Teams need permanent internet"), subject, action)]}]})).unwrap();
        validate(&req, &out).unwrap().proposals.remove(0)
    }

    fn hint(f: usize, p: usize, kind: Option<RelationKind>, focus_is_source: Option<bool>) -> Hint {
        Hint {
            focus_segment: f,
            partner_segment: p,
            drex: Some(DrexVote {
                kind,
                focus_is_source,
            }),
        }
    }

    #[test]
    fn drex_agreement_on_cited_propositions_makes_low_impact_kinds_agreed() {
        let p = proposal(
            "supports",
            "focus_to_partner",
            "related_referent",
            "compatible_action",
        );
        let (tier, a) = assess(
            &p,
            "f",
            &[hint(0, 0, Some(RelationKind::Supports), Some(true))],
            None,
        );
        assert_eq!(tier, Tier::Agreed);
        assert!(a.drex_agrees && a.drex_disagrees.is_empty());
        // Same kind but reversed direction is not agreement.
        let (tier, a) = assess(
            &p,
            "f",
            &[hint(0, 0, Some(RelationKind::Supports), Some(false))],
            None,
        );
        assert_eq!(
            (tier, a.held_by.as_deref()),
            (Tier::Possible, Some("drex_disagrees"))
        );
        // A Drex label on a non-cited proposition pair does not count.
        let (tier, a) = assess(
            &p,
            "f",
            &[hint(1, 1, Some(RelationKind::Supports), Some(true))],
            None,
        );
        assert_eq!((tier, a.drex_silent), (Tier::Possible, true));
    }

    #[test]
    fn high_impact_kinds_need_the_independent_verifier() {
        let p = proposal(
            "contradicts",
            "symmetric",
            "same_referent",
            "opposed_action",
        );
        let agree = [hint(0, 0, Some(RelationKind::Contradicts), None)];
        let (tier, a) = assess(&p, "f", &agree, None);
        assert_eq!(
            (tier, a.held_by.as_deref()),
            (Tier::Possible, Some("high_impact_verification_required"))
        );
        assert!(wants_verifier(&p, &a));
        assert_eq!(
            assess(&p, "f", &agree, Some(VerifierVerdict::Supports)).0,
            Tier::Agreed
        );
        assert_eq!(
            assess(&p, "f", &agree, Some(VerifierVerdict::Uncertain)).0,
            Tier::Possible
        );
        assert_eq!(
            assess(&p, "f", &agree, Some(VerifierVerdict::Refutes)).0,
            Tier::Possible
        );
    }

    #[test]
    fn no_ai_signal_ever_assigns_confirmed() {
        for kind in ["supports", "contradicts"] {
            let p = proposal(
                kind,
                if kind == "contradicts" {
                    "symmetric"
                } else {
                    "focus_to_partner"
                },
                "same_referent",
                if kind == "contradicts" {
                    "opposed_action"
                } else {
                    "compatible_action"
                },
            );
            let vote = hint(
                0,
                0,
                Some(p.kind),
                if p.symmetric { None } else { Some(true) },
            );
            for verdict in [
                None,
                Some(VerifierVerdict::Supports),
                Some(VerifierVerdict::Uncertain),
                Some(VerifierVerdict::Refutes),
            ] {
                assert!(assess(&p, "f", &[vote.clone()], verdict).0 < Tier::Confirmed);
            }
        }
    }

    #[test]
    fn disagreement_is_kept_visible() {
        let p = proposal(
            "contradicts",
            "symmetric",
            "same_referent",
            "opposed_action",
        );
        let (tier, a) = assess(
            &p,
            "f",
            &[
                hint(0, 0, None, None),
                hint(0, 0, Some(RelationKind::Extends), Some(true)),
            ],
            None,
        );
        assert_eq!(tier, Tier::Possible);
        assert_eq!(
            a.drex_disagrees,
            vec!["extends".to_string(), "no_relation".to_string()]
        );
    }

    /// Structural replay of the 13 historical CGv2 Grounded relations
    /// (verification-correctness-2026-11-23). Measured: all 5 incorrect and
    /// both disputed ones were Drex negatives promoted by Muse; the 6
    /// defensible ones were Drex positives. Assumes the reasoner reproduces
    /// each historical kind (the semantic replay itself needs live answers).
    #[test]
    fn historical_grounded_cases_never_reach_agreed_without_drex() {
        let cases = [
            ("G01", "supports", false),
            ("G02", "supports", false),
            ("G03", "supports", true),
            ("G04", "supports", true),
            ("G05", "supports", true),
            ("G06", "supports", true),
            ("G07", "contradicts", false),
            ("G08", "contradicts", false),
            ("G09", "contradicts", false),
            ("G10", "supersedes", false),
            ("G11", "duplicates", true),
            ("G12", "supersedes", true),
            ("G13", "supersedes", false),
        ];
        let mut agreed = Vec::new();
        for (case, kind, drex_positive) in cases {
            let (direction, subject, action) = match kind {
                "contradicts" => ("symmetric", "same_referent", "opposed_action"),
                "duplicates" => ("symmetric", "same_referent", "same_action"),
                "supersedes" => ("focus_to_partner", "same_referent", "same_action"),
                _ => ("focus_to_partner", "related_referent", "compatible_action"),
            };
            let p = proposal(kind, direction, subject, action);
            let orientation = if p.symmetric { None } else { Some(true) };
            let vote = if drex_positive { Some(p.kind) } else { None };
            let (tier, a) = assess(&p, "f", &[hint(0, 0, vote, orientation)], None);
            if tier >= Tier::Agreed {
                agreed.push(case);
            }
            if !drex_positive {
                assert_eq!(a.held_by.as_deref(), Some("drex_disagrees"), "{case}");
            }
        }
        // All 5 incorrect and both disputed stay Possible; G12 (defensible
        // supersession) waits for the independent verifier.
        assert_eq!(agreed, ["G03", "G04", "G05", "G06", "G11"]);
    }
}
