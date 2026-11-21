//! Versioned development validation receipt for selective Drex negatives.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

use super::{
    classification::{fingerprint, Descriptor, Policy, PIPELINE, PROMPT},
    embedding::digest,
    ONTOLOGY_VERSION,
};

pub const VERSION: &str = "cg2.drex-selective-negative.1";
pub const LANGUAGES: [&str; 3] = ["english", "bulgarian", "mixed"];
pub const MIN_FIT: usize = 16;
// A zero-error one-sided exact 95% family-wise bound below 5% per
// language (Bonferroni over three predeclared strata).
pub const MIN_VALIDATION_PER_LANGUAGE: usize = 80;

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
    pub minimum_confidence: f64,
    pub fit_eligible: usize,
    pub validation: BTreeMap<String, Validation>,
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
    pub fn matches(&self, descriptor: &Descriptor, policy: &Policy) -> bool {
        self.version == VERSION
            && descriptor.provider == "drex"
            && descriptor.model == "drex-max-v1.1"
            && descriptor.revision.as_deref() == Some("drex-max-v1.1")
            && self.descriptor == descriptor.key()
            && self.operation == binding()
            && self.policy == policy_key(policy)
            && self.fit_eligible >= MIN_FIT
            && (0.0..=1.0).contains(&self.minimum_confidence)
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
            && self.validation.len() == LANGUAGES.len()
            && LANGUAGES.into_iter().all(|language| {
                self.validation.get(language).is_some_and(|stats| {
                    stats.errors == 0 && stats.eligible >= MIN_VALIDATION_PER_LANGUAGE
                })
            })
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
