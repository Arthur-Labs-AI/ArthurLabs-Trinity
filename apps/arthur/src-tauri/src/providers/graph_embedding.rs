//! P1 capability catalog. No embedding generation or model download is performed.
use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, EmbeddingPreflight, ExecutionMode, ModelOption,
};

use super::ai::AiService;
use super::probe::ProbeOutcome;

pub const OPTIONS: [ModelOption; 3] = [
    ModelOption {
        id: "qwen3-0.6b",
        provider: "local-qwen",
        model: "Qwen/Qwen3-Embedding-0.6B",
        label: "Qwen3-Embedding-0.6B",
        revision: None,
        dimensions: 1024,
        mode: ExecutionMode::Local,
    },
    ModelOption {
        id: "qwen3-4b",
        provider: "local-qwen",
        model: "Qwen/Qwen3-Embedding-4B",
        label: "Qwen3-Embedding-4B",
        revision: None,
        dimensions: 2560,
        mode: ExecutionMode::Local,
    },
    ModelOption {
        id: "openai-small",
        provider: "openai",
        model: "text-embedding-3-small",
        label: "OpenAI text-embedding-3-small",
        revision: None,
        dimensions: 1536,
        mode: ExecutionMode::Cloud,
    },
];

pub fn locked_option(identity: &EmbeddingIdentity) -> Option<&'static ModelOption> {
    OPTIONS
        .iter()
        .find(|option| option.identity(identity.selected_at.clone()) == *identity)
}

impl EmbeddingPreflight for AiService {
    fn check<'a>(
        &'a self,
        option: &'a ModelOption,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Availability> + Send + 'a>> {
        Box::pin(async move {
            if option.mode == ExecutionMode::Local {
                // No native Qwen runtime/model installation is shipped by this build.
                return Availability::Unsupported;
            }
            if locked_option(&option.identity(String::new())).is_none() {
                return Availability::Unsupported;
            }
            match self
                .probe_provider_model(option.provider, option.model)
                .await
            {
                ProbeOutcome::Connected => Availability::Available,
                ProbeOutcome::InvalidCredential => Availability::InvalidCredential,
                ProbeOutcome::Unreachable => Availability::Unreachable,
                ProbeOutcome::Unavailable => Availability::Unavailable,
                ProbeOutcome::NotConfigured => Availability::NotConfigured,
            }
        })
    }
}
