//! Graph embedding catalog, readiness probes and factory for locked model spaces.
use crate::graph_v2::embedding::{Failure, Provider};
use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, EmbeddingPreflight, ExecutionMode, ModelOption,
};

use super::ai::AiService;
#[cfg(all(target_os = "macos", feature = "mac-app-store"))]
use super::graph_embeddings_bundled::{BundledGraph, REVISION};
use super::graph_embeddings_http::OpenAiGraph;
#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
use super::graph_embeddings_local::{LocalGraph, REVISION};
use super::probe::ProbeOutcome;

pub(crate) const BUNDLED_LOCAL: bool = cfg!(all(target_os = "macos", feature = "mac-app-store"));

pub const OPTIONS: [ModelOption; 3] = [
    ModelOption {
        id: "qwen3-0.6b",
        provider: "local-qwen",
        model: "Qwen/Qwen3-Embedding-0.6B",
        label: "Qwen3-Embedding-0.6B",
        revision: Some(REVISION),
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

pub(crate) async fn local_catalog_availability(
    ai: &AiService,
    option: &ModelOption,
) -> Availability {
    #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
    {
        if option.revision != Some(REVISION) {
            return Availability::Unsupported;
        }
        ai.bundled_graph_model()
            .map_or(Availability::NotConfigured, |model| {
                model.catalog_availability()
            })
    }
    #[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
    {
        ai.check(option).await
    }
}

pub(crate) fn for_project(
    ai: &AiService,
    identity: &EmbeddingIdentity,
) -> Result<Box<dyn Provider>, Failure> {
    match identity.mode {
        #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
        ExecutionMode::Local => Ok(Box::new(BundledGraph::for_project(
            identity,
            ai.bundled_graph_model().ok_or(Failure::Unavailable)?,
        )?)),
        #[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
        ExecutionMode::Local => Ok(Box::new(LocalGraph::for_project(identity)?)),
        ExecutionMode::Cloud => Ok(Box::new(OpenAiGraph::for_project(ai, identity)?)),
    }
}

impl EmbeddingPreflight for AiService {
    fn check<'a>(
        &'a self,
        option: &'a ModelOption,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Availability> + Send + 'a>> {
        Box::pin(async move {
            if option.mode == ExecutionMode::Local {
                #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
                return match (option.revision, self.bundled_graph_model()) {
                    (Some(REVISION), Some(model)) => model.verify().await,
                    (Some(REVISION), None) => Availability::NotConfigured,
                    _ => Availability::Unsupported,
                };
                #[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
                return match LocalGraph::for_project(&option.identity(String::new())) {
                    Ok(provider) => provider.availability().await,
                    Err(_) => Availability::Unsupported,
                };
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
