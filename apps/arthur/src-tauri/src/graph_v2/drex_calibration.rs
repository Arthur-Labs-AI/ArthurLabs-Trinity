//! Versioned development validation receipt for selective Drex routing.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

use super::{
    classification::{fingerprint, Descriptor, Policy, PIPELINE, PROMPT},
    embedding::digest,
    ontology::{Label, RelationKind},
    ONTOLOGY_VERSION,
};

pub const MODEL: &str = "drex-max-v1.2";
pub(crate) const PREVIOUS_MODEL: &str = "drex-max-v1.1";
pub const VERSION: &str = "cg2.drex-selective.4";
pub const LANGUAGES: [&str; 2] = ["english", "bulgarian"];
pub const MIN_FIT: usize = 16;
// Retain the existing evidence floors for production qualification.
// Only the two supported languages contribute to validation.
pub const MIN_VALIDATION_PER_LANGUAGE: usize = 80;
pub const MIN_POSITIVE_VALIDATION_PER_LANGUAGE: usize = 118;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Validation {
    pub eligible: usize,
    pub errors: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrexCalibration {
    pub version: String,
    pub descriptor: String,
    pub operation: String,
    pub policy: String,
    pub fit_sha256: String,
    pub validation_sha256: String,
    pub fit_review_sha256: String,
    pub validation_review_sha256: String,
    pub minimum_confidence: Option<f64>,
    pub fit_eligible: usize,
    pub validation: BTreeMap<String, Validation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub positives: BTreeMap<RelationKind, PositiveThreshold>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositiveThreshold {
    pub minimum_confidence: f64,
    pub fit_eligible: usize,
    pub validation: BTreeMap<String, Validation>,
}

fn validated(
    confidence: f64,
    fit_eligible: usize,
    validation: &BTreeMap<String, Validation>,
    minimum: usize,
) -> bool {
    (0.0..=1.0).contains(&confidence)
        && fit_eligible >= MIN_FIT
        && validation.len() == LANGUAGES.len()
        && LANGUAGES.into_iter().all(|language| {
            validation
                .get(language)
                .is_some_and(|stats| stats.errors == 0 && stats.eligible >= minimum)
        })
}

// Stored decisions retain their original model identity across adapter upgrades.
pub(super) fn is_drex_max_revision(model: &str, revision: Option<&str>) -> bool {
    matches!(model, MODEL | PREVIOUS_MODEL) && revision == Some(model)
}

pub fn binding() -> &'static str {
    // Pin the actual instructions, choice schema, input construction and
    // normalization, including the two source representations used on the wire.
    static OPERATION: OnceLock<String> = OnceLock::new();
    OPERATION.get_or_init(|| {
        fingerprint(&(
            PIPELINE,
            PROMPT,
            ONTOLOGY_VERSION,
            digest(include_bytes!("../providers/graph_drex.rs")),
            digest(include_bytes!("semantic_representation.rs")),
            digest(include_bytes!("classification.rs")),
            digest(include_bytes!("../graph_v2_classification_runtime.rs")),
            digest(include_bytes!("../storage/graph_v2_classification.rs")),
            digest(include_bytes!("semantic_contract.rs")),
            digest(include_bytes!("decision.rs")),
            digest(include_bytes!("ontology.rs")),
            digest(include_bytes!("claims.rs")),
            digest(include_bytes!("drex_calibration.rs")),
            digest(include_bytes!("../providers/graph_p6b_calibration.rs")),
        ))
    })
}

pub fn policy_key(policy: &Policy) -> String {
    // Caps are already pinned in each run manifest. They may defer an
    // escalation, but cannot make a pair eligible to terminate at S1.
    fingerprint(&(
        &policy.version,
        policy.seed,
        &policy.audit_ppm,
        &policy.high_risk,
        &policy.previous_error_claims,
    ))
}

pub fn sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && value.bytes().any(|b| b != b'0')
}

impl DrexCalibration {
    pub fn threshold(&self, label: Label) -> Option<f64> {
        match label {
            Label::NoRelation {} => self.minimum_confidence,
            Label::Relation { kind, .. } => self.positives.get(&kind).map(|r| r.minimum_confidence),
        }
    }

    pub fn matches(&self, descriptor: &Descriptor, policy: &Policy) -> bool {
        self.version == VERSION
            && descriptor.provider == "drex"
            && descriptor.model == MODEL
            && descriptor.revision.as_deref() == Some(MODEL)
            && self.descriptor == descriptor.key()
            && self.operation == binding()
            && self.policy == policy_key(policy)
            && (self.minimum_confidence.is_some() || !self.positives.is_empty())
            && self.minimum_confidence.map_or_else(
                || self.fit_eligible == 0 && self.validation.is_empty(),
                |confidence| {
                    validated(
                        confidence,
                        self.fit_eligible,
                        &self.validation,
                        MIN_VALIDATION_PER_LANGUAGE,
                    )
                },
            )
            && self.positives.values().all(|rule| {
                validated(
                    rule.minimum_confidence,
                    rule.fit_eligible,
                    &rule.validation,
                    MIN_POSITIVE_VALIDATION_PER_LANGUAGE,
                )
            })
            && self.fit_sha256 != self.validation_sha256
            && self.fit_review_sha256 != self.validation_review_sha256
            && [
                &self.fit_sha256,
                &self.validation_sha256,
                &self.fit_review_sha256,
                &self.validation_review_sha256,
            ]
            .into_iter()
            .all(|value| sha256(value))
    }
}

pub fn install(
    policy: &mut Policy,
    descriptor: &Descriptor,
    receipt: DrexCalibration,
) -> Result<(), &'static str> {
    if !receipt.matches(descriptor, policy) {
        return Err("Drex calibration is incompatible or lacks sufficient validation");
    }
    policy.calibration = Some(super::classification::Calibration {
        descriptor: receipt.descriptor.clone(),
        version: receipt.version.clone(),
        low_risk_min: 1.0,
        negative_min: 1.0,
        bins: vec![],
        drex_selective: Some(receipt),
    });
    Ok(())
}
