use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::claims::{ClaimId, Extraction, ExtractionStatus, RevisionId, Snapshot, Span};
use super::ontology::{Label, RelationKind};
use super::ONTOLOGY_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub id: String,
    pub a: ClaimId,
    pub b: ClaimId,
    pub a_revision: RevisionId,
    pub b_revision: RevisionId,
}

impl Pair {
    pub fn validate(
        &self,
        a: (&Extraction, &Snapshot),
        b: (&Extraction, &Snapshot),
    ) -> Result<(), &'static str> {
        if self.id.trim().is_empty()
            || self.a == self.b
            || self.a_revision != a.1.key.revision
            || self.b_revision != b.1.key.revision
            || a.1.key.project != b.1.key.project
            || a.1.key.object == b.1.key.object
        {
            return Err("invalid claim pair or project scope");
        }
        for ((extraction, snapshot), id) in [(a, &self.a), (b, &self.b)] {
            extraction.validate(snapshot)?;
            if extraction.status != ExtractionStatus::Complete
                || !extraction.claims.iter().any(|claim| &claim.id == id)
            {
                return Err("pair must reference complete extractions of supplied revisions");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceRole {
    Assertion,
    Context,
    Premise,
    Replacement,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub claim: ClaimId,
    pub span: Span,
    pub role: EvidenceRole,
}

pub fn validate_evidence(
    pair: &Pair,
    evidence: &[Evidence],
    a: (&Extraction, &Snapshot),
    b: (&Extraction, &Snapshot),
) -> Result<(), &'static str> {
    pair.validate(a, b)?;
    let mut grounded = BTreeSet::new();
    for item in evidence {
        let (extraction, snapshot) = if item.claim == pair.a {
            a
        } else if item.claim == pair.b {
            b
        } else {
            return Err("evidence references a claim outside its pair");
        };
        let claim = extraction
            .claims
            .iter()
            .find(|claim| claim.id == item.claim)
            .ok_or("evidence claim missing")?;
        item.span.validate(snapshot)?;
        if !claim
            .anchors
            .iter()
            .chain(&claim.context)
            .any(|span| span.covers(&item.span))
        {
            return Err("evidence outside claim anchors");
        }
        if item.role != EvidenceRole::Context
            && claim.anchors.iter().any(|span| span.covers(&item.span))
        {
            grounded.insert(&item.claim);
        }
    }
    if grounded.len() != 2 {
        return Err("both propositions require evidence");
    }
    for (extraction, id) in [(a.0, &pair.a), (b.0, &pair.b)] {
        let claim = extraction
            .claims
            .iter()
            .find(|claim| &claim.id == id)
            .ok_or("evidence claim missing")?;
        if claim.context.iter().chain(claim.qualifiers()).any(|span| {
            !evidence
                .iter()
                .any(|item| &item.claim == id && item.span.covers(span))
        }) {
            return Err("evidence omits claim context or qualifiers");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EscalationReason {
    UncalibratedConfidence,
    LowConfidence,
    AmbiguousDirection,
    CompetingKinds,
    ScopeOrTime,
    ComplexConditions,
    HighConsequence,
    ExplicitPrerequisite,
    ExistingVerifiedEdge,
    MissingEvidence,
    UntrustedInput,
    NegativeAudit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    ProviderUnavailable,
    Timeout,
    RateLimited,
    MalformedOutput,
    BudgetExhausted,
    ConsentDenied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confidence {
    pub self_reported: Option<f64>,
    pub calibrated: Option<CalibratedConfidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibratedConfidence {
    pub probability: f64,
    pub calibration_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "state",
    content = "detail",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Verdict {
    Classified(Label),
    Abstain,
    Failed(Failure),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judgement {
    pub ontology_version: String,
    pub candidate_id: String,
    pub a: ClaimId,
    pub b: ClaimId,
    pub a_revision: RevisionId,
    pub b_revision: RevisionId,
    pub provider: String,
    pub model: String,
    pub model_revision: Option<String>,
    pub prompt_version: String,
    pub verdict: Verdict,
    pub confidence: Confidence,
    pub uncertainties: Vec<EscalationReason>,
    pub competing_kinds: BTreeSet<RelationKind>,
    pub evidence: Vec<Evidence>,
}

impl Judgement {
    pub fn validate(&self, pair: &Pair) -> Result<(), &'static str> {
        if self.ontology_version != ONTOLOGY_VERSION
            || self.candidate_id != pair.id
            || self.a != pair.a
            || self.b != pair.b
            || self.a_revision != pair.a_revision
            || self.b_revision != pair.b_revision
            || [&self.provider, &self.model, &self.prompt_version]
                .iter()
                .any(|value| value.trim().is_empty())
        {
            return Err("judgement identity or provenance mismatch");
        }
        if self
            .confidence
            .self_reported
            .is_some_and(|p| !(0.0..=1.0).contains(&p))
            || self.confidence.calibrated.as_ref().is_some_and(|c| {
                !(0.0..=1.0).contains(&c.probability) || c.calibration_version.trim().is_empty()
            })
        {
            return Err("invalid confidence");
        }
        if let Verdict::Classified(Label::Relation { kind, direction }) = self.verdict {
            kind.endpoints(direction, &pair.a.0, &pair.b.0)?;
        } else if !self.evidence.is_empty() {
            return Err("only a positive verdict can propose relation evidence");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemOne {
    pub judgement: Judgement,
    pub escalation: Vec<EscalationReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemTwo {
    pub judgement: Judgement,
}

/// A semantic decision carries no permission to persist. Callers still need current
/// sources, semantic evidence verification, consent and transaction/user gates.
#[derive(Debug, PartialEq, Eq)]
pub enum Resolution {
    Semantic {
        verdict: Verdict,
        from_system_two: bool,
        disagreed: bool,
    },
    Deferred {
        failure: Option<Failure>,
    },
}

pub fn resolve(pair: &Pair, one: &SystemOne, two: Option<&SystemTwo>) -> Resolution {
    let first = one.judgement.validate(pair).map(|()| one.judgement.verdict);
    if let Some(two) = two {
        return match two.judgement.validate(pair).map(|()| two.judgement.verdict) {
            Ok(Verdict::Classified(label)) if two.judgement.competing_kinds.is_empty() => {
                Resolution::Semantic {
                    verdict: Verdict::Classified(label),
                    from_system_two: true,
                    disagreed: matches!(first, Ok(Verdict::Classified(other)) if other != label),
                }
            }
            Ok(Verdict::Failed(failure)) => Resolution::Deferred {
                failure: Some(failure),
            },
            Ok(_) => Resolution::Deferred { failure: None },
            Err(_) => Resolution::Deferred {
                failure: Some(Failure::MalformedOutput),
            },
        };
    }
    match first {
        Ok(Verdict::Failed(failure)) => Resolution::Deferred {
            failure: Some(failure),
        },
        Ok(Verdict::Classified(label))
            if one.escalation.is_empty()
                && one.judgement.uncertainties.is_empty()
                && one.judgement.competing_kinds.is_empty() =>
        {
            Resolution::Semantic {
                verdict: Verdict::Classified(label),
                from_system_two: false,
                disagreed: false,
            }
        }
        Ok(_) => Resolution::Deferred { failure: None },
        Err(_) => Resolution::Deferred {
            failure: Some(Failure::MalformedOutput),
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditSample {
    pub run_id: String,
    pub stratum: String,
    pub inclusion_ppm: u32,
    pub sampled: bool,
}

impl AuditSample {
    /// Caller determines confidence using its versioned calibration policy. Rates and
    /// strata come from the run configuration. Persist a privacy-safe seed identifier.
    pub fn select(
        seed: u64,
        run_id: &str,
        stratum: &str,
        pair: &Pair,
        inclusion_ppm: u32,
    ) -> Result<Self, &'static str> {
        if inclusion_ppm > 1_000_000 || run_id.trim().is_empty() || stratum.trim().is_empty() {
            return Err("invalid audit sampling configuration");
        }
        let mut hash = Sha256::new();
        hash.update(b"cg2.audit.1");
        hash.update(seed.to_be_bytes());
        for key in [run_id, stratum, &pair.id] {
            hash.update((key.len() as u64).to_be_bytes());
            hash.update(key.as_bytes());
        }
        let bucket = u64::from_be_bytes(hash.finalize()[..8].try_into().unwrap());
        let sampled = u128::from(bucket) * 1_000_000 < (u128::from(inclusion_ppm) << 64);
        Ok(Self {
            run_id: run_id.into(),
            stratum: stratum.into(),
            inclusion_ppm,
            sampled,
        })
    }

    pub fn inverse_weight(&self) -> Option<f64> {
        (self.sampled && (1..=1_000_000).contains(&self.inclusion_ppm))
            .then(|| 1_000_000.0 / f64::from(self.inclusion_ppm))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NegativeAudit {
    pub sample: AuditSample,
    pub candidate_id: String,
    pub policy_version: String,
    pub system_one: Label,
    pub system_two: Option<Verdict>,
    pub cost_microusd: Option<u64>,
}

impl NegativeAudit {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.system_one != Label::NO_RELATION
            || self.candidate_id.trim().is_empty()
            || self.policy_version.trim().is_empty()
            || self.sample.run_id.trim().is_empty()
            || self.sample.stratum.trim().is_empty()
            || self.sample.inclusion_ppm > 1_000_000
            || (self.sample.sampled && self.sample.inclusion_ppm == 0)
            || (!self.sample.sampled
                && (self.system_two.is_some()
                    || self.cost_microusd.is_some()
                    || self.sample.inclusion_ppm == 1_000_000))
        {
            return Err("inconsistent negative audit record");
        }
        Ok(())
    }

    pub fn recovered_positive(&self) -> bool {
        matches!(
            self.system_two,
            Some(Verdict::Classified(Label::Relation { .. }))
        )
    }
}
