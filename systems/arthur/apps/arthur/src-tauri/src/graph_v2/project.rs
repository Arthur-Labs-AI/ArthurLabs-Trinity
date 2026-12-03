use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionMode {
    Local,
    Cloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DistanceMetric {
    Cosine,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmbeddingIdentity {
    pub provider: String,
    pub model: String,
    pub revision: Option<String>,
    pub dimensions: u32,
    pub distance_metric: DistanceMetric,
    pub input_template: String,
    pub mode: ExecutionMode,
    pub selected_at: String,
}

impl EmbeddingIdentity {
    pub fn decode(raw: &str) -> Result<Self, &'static str> {
        fn valid_id(id: &str) -> bool {
            !id.is_empty()
                && id.len() <= 150
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_./:+".contains(&c))
        }
        if raw.len() > 1024 {
            return Err("embedding identity is too large");
        }
        let value: Self = serde_json::from_str(raw).map_err(|_| "invalid embedding identity")?;
        if !valid_id(&value.provider)
            || !valid_id(&value.model)
            || !valid_id(&value.input_template)
            || value.revision.as_deref().is_some_and(|r| !valid_id(r))
            || !(1..=65_536).contains(&value.dimensions)
            || time::OffsetDateTime::parse(
                &value.selected_at,
                &time::format_description::well_known::Rfc3339,
            )
            .is_err()
        {
            return Err("invalid embedding identity fields");
        }
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Availability {
    Unchecked,
    Available,
    Unsupported,
    NotConfigured,
    InvalidCredential,
    Unavailable,
    Unreachable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Initialization {
    PendingIndex,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEmbedding {
    pub identity: EmbeddingIdentity,
    pub availability: Availability,
    pub initialization: Initialization,
    pub cloud_consent: bool,
    #[serde(skip)]
    pub(crate) generation: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub option_id: String,
    pub confirmed: bool,
    pub cloud_consent: bool,
}

/// A deployment can provide a local runtime or use a cloud metadata probe. The
/// check takes only model metadata and never receives Knowledge Object content.
pub trait EmbeddingPreflight: Send + Sync {
    fn check<'a>(
        &'a self,
        model: &'a ModelOption,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Availability> + Send + 'a>>;
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub id: &'static str,
    pub provider: &'static str,
    pub model: &'static str,
    pub label: &'static str,
    pub revision: Option<&'static str>,
    pub dimensions: u32,
    pub mode: ExecutionMode,
}

impl ModelOption {
    pub fn identity(self, selected_at: String) -> EmbeddingIdentity {
        EmbeddingIdentity {
            provider: self.provider.into(),
            model: self.model.into(),
            revision: self.revision.map(str::to_owned),
            dimensions: self.dimensions,
            distance_metric: DistanceMetric::Cosine,
            input_template: "cg2.embedding.1".into(),
            mode: self.mode,
            selected_at,
        }
    }
}
