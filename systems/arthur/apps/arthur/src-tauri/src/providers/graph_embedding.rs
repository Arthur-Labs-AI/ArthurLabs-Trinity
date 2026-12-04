//! Graph embedding catalog, readiness probes and factory for locked model spaces.
use crate::graph_v2::embedding::{Failure, Provider};
use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, EmbeddingPreflight, ExecutionMode, ModelOption,
};

use super::ai::AiService;
#[cfg(all(target_os = "macos", feature = "bundled-models"))]
use super::graph_embeddings_bundled::{BundledGraph, REVISION};
use super::graph_embeddings_http::OpenAiGraph;
#[cfg(not(all(target_os = "macos", feature = "bundled-models")))]
use super::graph_embeddings_local::REVISION;
#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
use super::graph_embeddings_local::{LocalGraph, REVISION as OLLAMA_REVISION};
use super::probe::ProbeOutcome;

pub(crate) const BUNDLED_LOCAL: bool = cfg!(all(target_os = "macos", feature = "bundled-models"));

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

/// A project locked to Ollama keeps using it, also in a build that carries its own model.
#[cfg(not(all(target_os = "macos", feature = "mac-app-store")))]
pub(super) const OLLAMA: &[ModelOption] = &[ModelOption {
    revision: Some(OLLAMA_REVISION),
    ..OPTIONS[0]
}];
#[cfg(all(target_os = "macos", feature = "mac-app-store"))]
pub(super) const OLLAMA: &[ModelOption] = &[];

pub fn locked_option(identity: &EmbeddingIdentity) -> Option<&'static ModelOption> {
    OPTIONS
        .iter()
        .chain(OLLAMA)
        .find(|option| option.identity(identity.selected_at.clone()) == *identity)
}

pub(crate) async fn local_catalog_availability(
    ai: &AiService,
    option: &ModelOption,
) -> Availability {
    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    {
        if option.revision != Some(REVISION) {
            return Availability::Unsupported;
        }
        ai.bundled_graph_model()
            .map_or(Availability::NotConfigured, |model| {
                model.catalog_availability()
            })
    }
    #[cfg(not(all(target_os = "macos", feature = "bundled-models")))]
    {
        ai.check(option).await
    }
}

pub(crate) fn for_project(
    ai: &AiService,
    identity: &EmbeddingIdentity,
) -> Result<Box<dyn Provider>, Failure> {
    match identity.mode {
        #[cfg(all(
            target_os = "macos",
            feature = "bundled-models",
            not(feature = "mac-app-store")
        ))]
        ExecutionMode::Local if identity.revision.as_deref() == Some(OLLAMA_REVISION) => {
            Ok(Box::new(LocalGraph::for_project(identity)?))
        }
        #[cfg(all(target_os = "macos", feature = "bundled-models"))]
        ExecutionMode::Local => Ok(Box::new(BundledGraph::for_project(
            identity,
            ai.bundled_graph_model().ok_or(Failure::Unavailable)?,
        )?)),
        #[cfg(not(all(target_os = "macos", feature = "bundled-models")))]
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
                #[cfg(all(
                    target_os = "macos",
                    feature = "bundled-models",
                    not(feature = "mac-app-store")
                ))]
                if option.revision == Some(OLLAMA_REVISION) {
                    return match LocalGraph::for_project(&option.identity(String::new())) {
                        Ok(provider) => provider.availability().await,
                        Err(_) => Availability::Unsupported,
                    };
                }
                #[cfg(all(target_os = "macos", feature = "bundled-models"))]
                return match (option.revision, self.bundled_graph_model()) {
                    (Some(REVISION), Some(model)) => model.verify().await,
                    (Some(REVISION), None) => Availability::NotConfigured,
                    _ => Availability::Unsupported,
                };
                #[cfg(not(all(target_os = "macos", feature = "bundled-models")))]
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

#[cfg(all(
    test,
    target_os = "macos",
    feature = "bundled-models",
    not(feature = "mac-app-store")
))]
mod ollama_tests {
    use super::*;

    #[test]
    fn an_ollama_project_stays_supported_beside_the_bundled_model() {
        let bundled = OPTIONS[0].identity("2026-12-03T00:00:00Z".into());
        let ollama = OLLAMA[0].identity("2026-12-03T00:00:00Z".into());
        assert_ne!(bundled.revision, ollama.revision);
        assert_eq!(
            locked_option(&ollama).and_then(|o| o.revision),
            OLLAMA[0].revision
        );
        assert!(LocalGraph::for_project(&ollama).is_ok());
        assert!(LocalGraph::for_project(&bundled).is_err());
    }
}
