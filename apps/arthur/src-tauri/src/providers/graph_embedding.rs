//! P1 capability catalog. No embedding generation or model download is performed.
use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, EmbeddingPreflight, ExecutionMode, ModelOption,
};

use super::ai::AiService;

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
        _option: &'a ModelOption,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Availability> + Send + 'a>> {
        // No local embedding runtime is shipped. Luna, the only allowed OpenAI
        // model for CGv2, does not support the embeddings endpoint.
        Box::pin(async { Availability::Unsupported })
    }
}
