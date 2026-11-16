use serde::Serialize;
use sha2::{Digest, Sha256};

use super::project::EmbeddingIdentity;

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn space(identity: &EmbeddingIdentity) -> String {
    digest(&serde_json::to_vec(identity).expect("identity contains only serializable fields"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Unsupported,
    ConsentDenied,
    Unavailable,
    Credential,
    Timeout,
    Interrupted,
    Rejected,
    Malformed,
    WrongSpace,
    WrongDimension,
    PartialBatch,
    Budget,
    Stale,
    Corrupt,
}

impl Failure {
    pub fn code(self) -> String {
        serde_json::to_value(self)
            .expect("enum serializes")
            .as_str()
            .expect("unit enum")
            .to_owned()
    }
}

pub struct Batch {
    pub provider: String,
    pub model: String,
    pub model_revision: Option<String>,
    pub inputs: Vec<Option<Vec<f32>>>,
    pub input_tokens: Option<u64>,
}

pub trait Provider: Send + Sync {
    fn identity(&self) -> &EmbeddingIdentity;
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Batch, Failure>> + Send + 'a>>;
}

pub fn normalize(mut values: Vec<f32>, dimensions: usize) -> Result<Vec<f32>, Failure> {
    if values.len() != dimensions {
        return Err(Failure::WrongDimension);
    }
    let sum = values.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    if !sum.is_finite() || sum <= 0.0 {
        return Err(Failure::Malformed);
    }
    let norm = sum.sqrt();
    for value in &mut values {
        *value = (f64::from(*value) / norm) as f32;
    }
    Ok(values)
}

pub fn decode(bytes: &[u8], dimensions: usize) -> Result<Vec<f32>, Failure> {
    if dimensions == 0 || bytes.len() != dimensions * 4 {
        return Err(Failure::Corrupt);
    }
    let values: Vec<_> = bytes
        .chunks_exact(4)
        .map(|part| f32::from_le_bytes(part.try_into().expect("exact chunk")))
        .collect();
    let energy = values.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    if (energy - 1.0).abs() <= 0.001 {
        Ok(values)
    } else {
        Err(Failure::Corrupt)
    }
}
