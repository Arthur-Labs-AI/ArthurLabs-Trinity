//! Explicit native P2 entry point for a locked provider. It is not scheduled
//! or registered with Tauri.
use std::sync::atomic::AtomicBool;

use crate::graph_v2::{embedding::Failure, project::ExecutionMode};
use crate::providers::{ai::AiService, graph_embeddings_http::OpenAiGraph};
use crate::storage::{
    capture_store::CaptureStore,
    graph_v2_index::{IndexBudget, IndexError, IndexReport},
    project_store::ProjectError,
};

pub(crate) async fn reconcile_configured_graph_index(
    store: &CaptureStore,
    project: &str,
    after: &str,
    ai: &AiService,
    budget: &IndexBudget,
    stop: &AtomicBool,
) -> Result<IndexReport, IndexError> {
    let config = store
        .graph_embedding(project)?
        .ok_or(ProjectError::GraphPaused)?;
    if config.identity.mode == ExecutionMode::Local {
        return Err(Failure::Unsupported.into());
    }
    if !config.cloud_consent {
        return Err(Failure::ConsentDenied.into());
    }
    if budget.max_cost_microusd.is_none() || budget.rate.is_none_or(|rate| rate == 0) {
        return Err(Failure::Budget.into());
    }
    let provider = OpenAiGraph::for_project(ai, &config.identity)?;
    store
        .reconcile_graph_index(project, after, &provider, budget, stop)
        .await
}
