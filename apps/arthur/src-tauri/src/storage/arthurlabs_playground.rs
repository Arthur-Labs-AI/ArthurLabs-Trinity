//! Offline provisioning through the same native writes as interactive captures.
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use super::{
    capture_store::{CaptureStore, CreateCaptureInput},
    knowledge_store::NewKnowledgeObject,
};
use crate::{
    graph_v2::project::{Availability, Initialization},
    providers::{
        ai_config::AiConfigStore,
        graph_embedding::{locked_option, OPTIONS},
        registry::ProviderId,
        secrets::{FileSecretStore, SecretStore},
    },
    runtime::NativeRuntime,
};

const PROFILE: &str = "dev.kaloyan.arthur.arthurlabs";
const PROJECT: &str = "CGv2 Playground — ArthurLabs";
const RETEST: &str = "CGv2 Playground — ArthurLabs Retest";
const CORPUS: &str =
    include_str!("../../../../../docs/architecture/cognitive-graph-v2/arthurlabs-playground.tsv");

pub(super) fn prepare(store: &CaptureStore, name: &str) -> String {
    let option = OPTIONS.iter().find(|o| o.id == "openai-small").unwrap();
    let project = store
        .list_projects(true)
        .unwrap()
        .into_iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| {
            let selected = time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap();
            store
                .stage_graph_project(name, &option.identity(selected))
                .unwrap()
        });
    assert!(project.archived_at.is_none());
    assert_eq!(
        locked_option(
            &store
                .graph_embedding(&project.id)
                .unwrap()
                .unwrap()
                .identity
        )
        .map(|o| o.id),
        Some(option.id)
    );
    let mut existing = store
        .list_in(Some(&project.id))
        .unwrap()
        .into_iter()
        .map(|capture| (capture.content, capture.id))
        .collect::<BTreeMap<_, _>>();
    let mut ids = BTreeSet::new();
    for line in CORPUS.lines().skip(1) {
        let fields = line.splitn(4, '\t').collect::<Vec<_>>();
        let [_, _, title, body] = fields.as_slice() else {
            panic!("invalid corpus row");
        };
        let content = format!("{title}\n\n{body}");
        let source_end = content.chars().count() as i64;
        let id = existing.remove(&content).unwrap_or_else(|| {
            store
                .create(CreateCaptureInput {
                    source: "text".into(),
                    content,
                    project_id: Some(project.id.clone()),
                })
                .unwrap()
                .id
        });
        assert!(
            ids.insert(id.clone()),
            "duplicate source in playground corpus"
        );
        let objects = store
            .record_distillation(
                &id,
                vec![NewKnowledgeObject {
                    kind: "idea".into(),
                    title: (*title).into(),
                    body: (*body).into(),
                    source_start: 0,
                    source_end,
                }],
            )
            .unwrap();
        assert_eq!(objects.len(), 1);
    }
    assert_eq!(ids.len(), 40);
    store.set_active_project(&project.id).unwrap();
    project.id
}

fn verify_untouched(root: &Path, id: &str) {
    let store = NativeRuntime::acquire(root).unwrap();
    assert_eq!(store.active_project_id().unwrap(), id);
    let ideas = store.list_knowledge_objects_in(Some(id)).unwrap();
    assert_eq!(ideas.len(), 40);
    for idea in ideas {
        let capture = store
            .get_capture(&idea.provenance.capture_id)
            .unwrap()
            .unwrap();
        assert_eq!(capture.content, format!("{}\n\n{}", idea.title, idea.body));
        assert_eq!(capture.project_id, id);
        assert_eq!(
            idea.provenance.source_end as usize,
            capture.content.chars().count()
        );
    }
    assert_eq!(store.list_in(Some(id)).unwrap().len(), 40);
    assert!(!store.app_graph_enrolled(id).unwrap());
    let page = serde_json::to_value(store.app_graph_page(id, Some(""), Some("")).unwrap()).unwrap();
    assert_eq!(page["nodes"], serde_json::json!([]));
    assert_eq!(page["relations"], serde_json::json!([]));
    assert!(store.project_graph(id).unwrap().relations.is_empty());
    let embedding = store.graph_embedding(id).unwrap().unwrap();
    assert_eq!(embedding.identity.model, "text-embedding-3-small");
    assert_eq!(embedding.identity.dimensions, 1536);
    assert_eq!(embedding.availability, Availability::Unchecked);
    assert_eq!(embedding.initialization, Initialization::Paused);
    assert!(!embedding.cloud_consent);
}

#[test]
fn arthurlabs_is_idempotent_and_starts_without_analysis() {
    let root = tempfile::tempdir().unwrap();
    let id = {
        let store = NativeRuntime::acquire(root.path()).unwrap();
        let id = prepare(&store, PROJECT);
        assert_eq!(prepare(&store, PROJECT), id);
        let retest = prepare(&store, RETEST);
        assert_ne!(retest, id);
        assert_eq!(prepare(&store, RETEST), retest);
        assert_eq!(store.list_knowledge_objects_in(Some(&id)).unwrap().len(), 40);
        retest
    };
    verify_untouched(root.path(), &id);
}

#[test]
#[ignore = "explicit offline export to the isolated ArthurLabs development profile"]
fn export_arthurlabs_playground() {
    let path = std::path::PathBuf::from(std::env::var_os("ARTHUR_PLAYGROUND_PROFILE").unwrap());
    assert!(path.is_absolute() && path.file_name().and_then(|s| s.to_str()) == Some(PROFILE));
    let name = match std::env::var("ARTHUR_PLAYGROUND_RETEST").as_deref() {
        Ok("1") => RETEST,
        Err(std::env::VarError::NotPresent) => PROJECT,
        _ => panic!("ARTHUR_PLAYGROUND_RETEST must be 1 or unset"),
    };
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        let id = prepare(&store, name);
        assert_eq!(prepare(&store, name), id);
        id
    };
    let setup = AiConfigStore::new(path.join("ai/config.json"));
    if !setup.read().exists {
        setup.set_setup_completed(true).unwrap();
    }
    verify_untouched(&path, &id);
    let secrets = FileSecretStore::new(path.join("credentials"));
    println!(
        "project_id={id} ideas=40 openai_configured={} drex_configured={}",
        secrets.has(ProviderId::OpenAi),
        secrets.has(ProviderId::Drex)
    );
}
