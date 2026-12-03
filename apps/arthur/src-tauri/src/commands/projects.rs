use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::commands::integration;
use crate::graph::integration::ChangedKnowledge;
use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, EmbeddingPreflight, ExecutionMode, ModelOption,
    ProjectEmbedding, Selection,
};
use crate::providers::{ai::AiService, graph_embedding};
use crate::runtime::RuntimeHandle;
use crate::storage::capture_store::Capture;
use crate::storage::knowledge_store::KnowledgeObject;
use crate::storage::project_store::{Project, ProjectError, ProjectGraph};

type Result<T> = std::result::Result<T, ProjectError>;

#[tauri::command]
pub fn list_projects(
    store: State<'_, RuntimeHandle>,
    include_archived: Option<bool>,
) -> Result<Vec<Project>> {
    store.list_projects(include_archived.unwrap_or(false))
}

#[tauri::command]
pub fn get_project(store: State<'_, RuntimeHandle>, project_id: String) -> Result<Project> {
    store.get_project(&project_id)
}

#[tauri::command]
pub async fn create_project(
    store: State<'_, RuntimeHandle>,
    ai: State<'_, Arc<AiService>>,
    name: String,
    embedding_selection: Option<Selection>,
) -> Result<Project> {
    let Some(selection) = embedding_selection.or_else(|| ai.default_graph_embedding()) else {
        return store.create_project(&name);
    };
    let identity = validate_selection(ai.inner().as_ref(), &selection).await?;
    store.create_graph_project(&name, &identity, selection.cloud_consent)
}

#[tauri::command]
pub async fn set_default_graph_embedding(
    ai: State<'_, Arc<AiService>>,
    selection: Selection,
) -> Result<crate::providers::ai::AiConfig> {
    validate_selection(ai.inner().as_ref(), &selection).await?;
    ai.set_default_graph_embedding(selection)
        .map_err(|_| ProjectError::Storage("could not save the default embedding model".into()))?;
    Ok(ai.snapshot())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingChoice {
    #[serde(flatten)]
    option: ModelOption,
    availability: Availability,
    bundled: bool,
}

#[tauri::command]
pub async fn list_graph_embedding_options(
    ai: State<'_, Arc<AiService>>,
) -> Result<Vec<EmbeddingChoice>> {
    let mut choices = Vec::new();
    for option in graph_embedding::OPTIONS
        .into_iter()
        .filter(|option| option.id != "qwen3-4b")
    {
        let availability = if option.mode == ExecutionMode::Local {
            graph_embedding::local_catalog_availability(&ai, &option).await
        } else if ai.has_credential(option.provider).unwrap_or(false) {
            Availability::Unchecked
        } else {
            Availability::NotConfigured
        };
        choices.push(EmbeddingChoice {
            option,
            availability,
            bundled: option.mode == ExecutionMode::Local && graph_embedding::BUNDLED_LOCAL,
        });
    }
    Ok(choices)
}

async fn validate_selection(
    probe: &dyn EmbeddingPreflight,
    selection: &Selection,
) -> Result<EmbeddingIdentity> {
    let option = graph_embedding::OPTIONS
        .iter()
        .find(|option| option.id == selection.option_id)
        .ok_or(ProjectError::EmbeddingSelectionRequired)?;
    if !selection.confirmed || (option.mode == ExecutionMode::Cloud) != selection.cloud_consent {
        return Err(ProjectError::EmbeddingSelectionRequired);
    }
    let available = probe.check(option).await;
    if available != Availability::Available {
        return Err(ProjectError::EmbeddingUnavailable(available));
    }
    let timestamp = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| ProjectError::Storage("invalid selection timestamp".into()))?;
    Ok(option.identity(timestamp))
}

#[tauri::command]
pub fn get_graph_embedding(
    store: State<'_, RuntimeHandle>,
    project_id: String,
) -> Result<Option<ProjectEmbedding>> {
    store.graph_embedding(&project_id)
}

#[tauri::command]
pub async fn initialize_inbox_graph(
    store: State<'_, RuntimeHandle>,
    ai: State<'_, Arc<AiService>>,
    selection: Selection,
) -> Result<ProjectEmbedding> {
    let identity = validate_selection(ai.inner().as_ref(), &selection).await?;
    store.initialize_inbox_graph(&identity, selection.cloud_consent)
}

#[tauri::command]
pub async fn set_graph_embedding_consent(
    store: State<'_, RuntimeHandle>,
    ai: State<'_, Arc<AiService>>,
    project_id: String,
    enabled: bool,
) -> Result<ProjectEmbedding> {
    let current = store
        .graph_embedding(&project_id)?
        .ok_or(ProjectError::GraphPaused)?;
    if current.identity.mode != ExecutionMode::Cloud {
        return Err(ProjectError::EmbeddingSelectionRequired);
    }
    if !enabled {
        return store.set_graph_embedding_state(
            &project_id,
            &current,
            false,
            Availability::Unchecked,
        );
    }
    let option = graph_embedding::locked_option(&current.identity).ok_or(
        ProjectError::EmbeddingUnavailable(Availability::Unsupported),
    )?;
    let availability = ai.check(option).await;
    if availability != Availability::Available {
        return Err(ProjectError::EmbeddingUnavailable(availability));
    }
    store.set_graph_embedding_state(&project_id, &current, true, availability)
}

#[tauri::command]
pub fn rename_project(
    store: State<'_, RuntimeHandle>,
    project_id: String,
    name: String,
) -> Result<Project> {
    store.rename_project(&project_id, &name)
}

#[tauri::command]
pub fn archive_project(store: State<'_, RuntimeHandle>, project_id: String) -> Result<Project> {
    store.archive_project(&project_id)
}

#[tauri::command]
pub fn restore_project(store: State<'_, RuntimeHandle>, project_id: String) -> Result<Project> {
    store.restore_project(&project_id)
}

/// Moves a capture only. Objects already distilled from it stay where they are.
#[tauri::command]
pub fn move_capture(
    store: State<'_, RuntimeHandle>,
    capture_id: String,
    project_id: String,
) -> Result<Capture> {
    store.move_capture(&capture_id, &project_id)
}

/// Moves one object. No revision, provenance or lineage change.
#[tauri::command]
pub fn move_knowledge_object(
    app: AppHandle,
    store: State<'_, RuntimeHandle>,
    object_id: String,
    project_id: String,
) -> Result<KnowledgeObject> {
    let object = store.move_knowledge_object(&object_id, &project_id)?;
    // Existing v1 integration receives the same notification after an accepted move.
    if let Ok(Some(revision_id)) = store.current_revision_id_of(&object.id) {
        integration::notify(&app, ChangedKnowledge::moved(&object.id, &revision_id));
    }
    Ok(object)
}

/// The active project, with the Inbox as the fallback when none is stored or the stored one is archived.
#[tauri::command]
pub fn get_active_project(store: State<'_, RuntimeHandle>) -> Result<Project> {
    let id = store.active_project_id()?;
    store.get_project(&id)
}

#[tauri::command]
pub fn set_active_project(store: State<'_, RuntimeHandle>, project_id: String) -> Result<Project> {
    store.set_active_project(&project_id)?;
    store.get_project(&project_id)
}

#[tauri::command]
pub fn get_project_graph(
    store: State<'_, RuntimeHandle>,
    project_id: String,
) -> Result<ProjectGraph> {
    store.project_graph(&project_id)
}

#[cfg(test)]
mod graph_onboarding_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Probe(Availability, AtomicUsize);

    impl EmbeddingPreflight for Probe {
        fn check<'a>(
            &'a self,
            _: &'a ModelOption,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Availability> + Send + 'a>>
        {
            self.1.fetch_add(1, Ordering::Relaxed);
            Box::pin(async move { self.0 })
        }
    }

    #[test]
    fn selection_requires_confirmation_and_cloud_permission_before_any_probe() {
        let probe = Probe(Availability::Available, AtomicUsize::new(0));
        let run = |option_id: &str, confirmed, cloud_consent| {
            tauri::async_runtime::block_on(validate_selection(
                &probe,
                &Selection {
                    option_id: option_id.into(),
                    confirmed,
                    cloud_consent,
                },
            ))
        };
        for input in [
            ("openai-small", true, false),
            ("openai-small", false, true),
            ("unknown", true, true),
            ("qwen3-0.6b", true, true),
        ] {
            assert_eq!(
                run(input.0, input.1, input.2),
                Err(ProjectError::EmbeddingSelectionRequired)
            );
        }
        assert_eq!(probe.1.load(Ordering::Relaxed), 0);
        assert_eq!(
            run("openai-small", true, true).unwrap().mode,
            ExecutionMode::Cloud
        );
        assert_eq!(
            run("qwen3-0.6b", true, false).unwrap().mode,
            ExecutionMode::Local
        );
        assert_eq!(probe.1.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn unavailable_metadata_probe_cannot_create_a_validated_selection() {
        let selection = Selection {
            option_id: "openai-small".into(),
            confirmed: true,
            cloud_consent: true,
        };
        for state in [
            Availability::Unavailable,
            Availability::InvalidCredential,
            Availability::Unreachable,
        ] {
            let probe = Probe(state, AtomicUsize::new(0));
            assert_eq!(
                tauri::async_runtime::block_on(validate_selection(&probe, &selection)),
                Err(ProjectError::EmbeddingUnavailable(state))
            );
        }
    }
}
