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
        assert_eq!(
            store.list_knowledge_objects_in(Some(&id)).unwrap().len(),
            40
        );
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

#[test]
#[ignore = "explicit fresh GUI acceptance project; close the target application first"]
fn export_fresh_gui_playground() {
    let path = std::path::PathBuf::from(std::env::var_os("ARTHUR_GUI_PROFILE").unwrap());
    let controlled = std::env::var("ARTHUR_GUI_CONTROLLED").as_deref() == Ok("1");
    let profile = if controlled {
        "dev.kaloyan.arthur.cg2journey"
    } else {
        PROFILE
    };
    assert!(path.is_absolute() && path.file_name().and_then(|s| s.to_str()) == Some(profile));
    let name = if controlled {
        "CGv2 Playground — GUI Acceptance (Controlled)"
    } else {
        "CGv2 Playground — GUI Acceptance (Live Ready)"
    };
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        assert!(
            !store
                .list_projects(true)
                .unwrap()
                .iter()
                .any(|project| project.name == name),
            "refuse to reuse a GUI acceptance project or its attempt history"
        );
        prepare(&store, name)
    };
    verify_untouched(&path, &id);
    if controlled {
        let store = NativeRuntime::acquire(&path).unwrap();
        let config = store.graph_embedding(&id).unwrap().unwrap();
        store
            .set_graph_embedding_state(&id, &config, true, Availability::Available)
            .unwrap();
        // These are loopback-only fixture credentials, never a copy of real keys.
        use crate::providers::credentials::ApiKey;
        let secrets = FileSecretStore::new(path.join("credentials"));
        for provider in [ProviderId::OpenAi, ProviderId::Drex] {
            if let Some(existing) = secrets.get(provider) {
                assert!(
                    existing.expose() == "cg2-loopback-fixture",
                    "refuse a non-fixture credential"
                );
            }
            secrets
                .set(provider, &ApiKey::parse("cg2-loopback-fixture").unwrap())
                .unwrap();
        }
        AiConfigStore::new(path.join("ai/config.json"))
            .set_setup_completed(true)
            .unwrap();
    }
    println!("fresh_gui_project={id} ideas=40 controlled={controlled}");
}

#[test]
#[ignore = "offline preparation of a two-source live GUI smoke; inference still requires owner approval"]
fn export_live_gui_smoke() {
    let path = std::path::PathBuf::from(std::env::var_os("ARTHUR_GUI_PROFILE").unwrap());
    assert!(path.is_absolute() && path.file_name().and_then(|s| s.to_str()) == Some(PROFILE));
    let store = NativeRuntime::acquire(&path).unwrap();
    let name = "CGv2 Live Smoke — 2 Synthetic Sources (Awaiting Approval)";
    assert!(!store
        .list_projects(true)
        .unwrap()
        .iter()
        .any(|project| project.name == name));
    let active = store.active_project_id().unwrap();
    let identity = OPTIONS
        .iter()
        .find(|option| option.id == "openai-small")
        .unwrap()
        .identity("2026-11-22T00:00:00Z".into());
    let project = store.stage_graph_project(name, &identity).unwrap();
    for title in ["Synthetic catalogue entry", "Synthetic inspection note"] {
        let body = "The ceramic tile is blue.";
        let content = format!("{title}\n\n{body}");
        let length = content.chars().count() as i64;
        let capture = store
            .create(CreateCaptureInput {
                source: "text".into(),
                content,
                project_id: Some(project.id.clone()),
            })
            .unwrap();
        store
            .record_distillation(
                &capture.id,
                vec![NewKnowledgeObject {
                    kind: "idea".into(),
                    title: title.into(),
                    body: body.into(),
                    source_start: 0,
                    source_end: length,
                }],
            )
            .unwrap();
    }
    store.set_active_project(&active).unwrap();
    assert_eq!(
        store
            .list_knowledge_objects_in(Some(&project.id))
            .unwrap()
            .len(),
        2
    );
    assert!(!store.app_graph_enrolled(&project.id).unwrap());
    let graph = serde_json::to_value(
        store
            .app_graph_page(&project.id, Some(""), Some(""))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(graph["nodes"], serde_json::json!([]));
    assert_eq!(graph["relations"], serde_json::json!([]));
    println!(
        "live_smoke_project={} sources=2 inference=not_authorized",
        project.id
    );
}

#[test]
#[ignore = "explicit owner-authorized fresh Muse full-corpus project; close Arthur first"]
fn export_muse_live_playground() {
    let path = std::path::PathBuf::from(std::env::var_os("ARTHUR_GUI_PROFILE").unwrap());
    assert!(path.is_absolute() && path.file_name().and_then(|s| s.to_str()) == Some(PROFILE));
    assert_eq!(
        std::env::var("ARTHUR_MUSE_FULL_RUN_APPROVED").as_deref(),
        Ok("YES")
    );
    let name = "CGv2 Playground — Muse Live (40 ideas)";
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        assert!(!store
            .list_projects(true)
            .unwrap()
            .iter()
            .any(|p| p.name == name));
        prepare(&store, name)
    };
    verify_untouched(&path, &id);
    let config_path = path.join("graph-diagnostic-config.json");
    let mut config: serde_json::Value = std::fs::read(&config_path)
        .ok()
        .map(|b| serde_json::from_slice(&b).unwrap())
        .unwrap_or(serde_json::json!({"version":1,"projects":{}}));
    assert_eq!(config["version"], 1);
    config["projects"][&id] = serde_json::json!({"language_provider":"opencode","unlimited":true});
    let temp = config_path.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec_pretty(&config).unwrap()).unwrap();
    std::fs::rename(temp, config_path).unwrap();
    println!("muse_live_project={id} sources=40 inference=not_started consent=GUI_required");
}

#[test]
#[ignore = "explicit owner-authorized clean-room provisioning; raw ideas only, no inference"]
fn export_cleanroom_live_qualification() {
    let path = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_CLEANROOM_PROFILE").expect("fresh profile required"),
    );
    assert!(
        path.is_absolute()
            && path.file_name().and_then(|s| s.to_str())
                == Some("dev.kaloyan.arthur.cg2-cleanroom-20261124")
    );
    assert!(
        !path.exists(),
        "refuse to reuse any prior profile or attempt state"
    );
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        prepare(&store, "CGv2 Clean-Room — Muse Policy 11 (40 ideas)")
    };
    verify_untouched(&path, &id);
    let store = NativeRuntime::acquire(&path).unwrap();
    for table in [
        "cg2_claim_projections",
        "cg2_embeddings",
        "cg2_semantic_runs",
        "cg2_semantic_observations",
        "cg2_semantic_requests",
        "cg2_verification_attempts",
        "cg2_claim_relations",
        "cg2_relation_history",
        "cg2_evolution_jobs",
        "cg2_discovery_deltas",
    ] {
        assert_eq!(
            store.query_i64_for_test(&format!("SELECT count(*) FROM {table}")),
            0,
            "{table} must start empty"
        );
    }
    AiConfigStore::new(path.join("ai/config.json"))
        .set_setup_completed(true)
        .unwrap();
    std::fs::write(path.join("graph-diagnostic-config.json"),serde_json::to_vec_pretty(&serde_json::json!({"version":1,"projects":{&id:{"language_provider":"opencode","unlimited":true}}})).unwrap()).unwrap();
    println!("cleanroom_project={id} sources=40 claims=0 vectors=0 decisions=0 edges=0 inference=not_started");
}

/// CGv2.5 Phase 0c: a fresh, isolated qualification profile with the original
/// 40 ideas and every Phase 0 flag enabled. Raw ideas only; no claims,
/// vectors or decisions are reused, and no inference is started here.
#[test]
#[ignore = "explicit owner-authorized Phase 0c provisioning; raw ideas only, no inference"]
fn export_phase0c_live_qualification() {
    // One fresh profile per cold run (run 1 debug, run 2 release).
    const PHASE0C: [&str; 3] = [
        "dev.kaloyan.arthur.cg25-phase0c-20261124",
        "dev.kaloyan.arthur.cg25-phase0c-r2-20261124",
        "dev.kaloyan.arthur.cg25-phase0c-r3-20261124",
    ];
    let jobs: Option<usize> = std::env::var("ARTHUR_PHASE0C_JOBS")
        .ok()
        .map(|v| v.parse().unwrap());
    let path = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_PHASE0C_PROFILE").expect("fresh profile required"),
    );
    assert!(
        path.is_absolute()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| PHASE0C.contains(&n))
    );
    assert_eq!(
        std::env::var("ARTHUR_PHASE0C_APPROVED").as_deref(),
        Ok("YES")
    );
    // Only pre-copied credential files may exist; no prior database or attempt state.
    if path.exists() {
        for entry in std::fs::read_dir(&path).unwrap() {
            assert_eq!(
                entry.unwrap().file_name(),
                "credentials",
                "refuse to reuse prior profile state"
            );
        }
    }
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        prepare(&store, "CGv2.5 Phase 0c — Live Qualification (40 ideas)")
    };
    verify_untouched(&path, &id);
    let store = NativeRuntime::acquire(&path).unwrap();
    for table in [
        "cg2_claim_projections",
        "cg2_embeddings",
        "cg2_semantic_runs",
        "cg2_semantic_observations",
        "cg2_semantic_requests",
        "cg2_verification_attempts",
        "cg2_claim_relations",
        "cg2_relation_history",
        "cg2_evolution_jobs",
        "cg2_discovery_deltas",
    ] {
        assert_eq!(
            store.query_i64_for_test(&format!("SELECT count(*) FROM {table}")),
            0,
            "{table} must start empty"
        );
    }
    assert_eq!(
        store.query_i64_for_test("PRAGMA user_version"),
        crate::storage::migrations::SCHEMA_VERSION
    );
    AiConfigStore::new(path.join("ai/config.json"))
        .set_setup_completed(true)
        .unwrap();
    std::fs::write(
        path.join("graph-diagnostic-config.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "projects": {&id: {
            "language_provider": "opencode", "unlimited": true,
            "cg25": if let Some(jobs) = jobs {
                serde_json::json!({"concurrency": true, "pipelined": true, "selective_negative_diagnostic": true, "pipelined_jobs": jobs})
            } else {
                serde_json::json!({"concurrency": true, "pipelined": true, "selective_negative_diagnostic": true})
            }
        }}}))
        .unwrap(),
    )
    .unwrap();
    println!("phase0c_project={id} sources=40 claims=0 vectors=0 decisions=0 edges=0 schema={} inference=not_started",
        crate::storage::migrations::SCHEMA_VERSION);
}

/// CGv2.5 final core qualification: one fresh isolated profile with the
/// original 40 ideas and the complete Phase 1 pipeline enabled. Raw ideas
/// only; nothing is reused and no inference is started here.
#[test]
#[ignore = "explicit owner-authorized CGv2.5 qualification provisioning; raw ideas only, no inference"]
fn export_cg25_qualification() {
    // One fresh profile per authorized run (r2: re-run on the fixed build).
    const PROFILES: [&str; 2] = [
        "dev.kaloyan.arthur.cg25-qual-20261125",
        "dev.kaloyan.arthur.cg25-qual-r2-20261125",
    ];
    let path = std::path::PathBuf::from(
        std::env::var_os("ARTHUR_CG25_QUAL_ROOT").expect("fresh profile required"),
    );
    assert!(
        path.is_absolute()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| PROFILES.contains(&n))
    );
    assert_eq!(
        std::env::var("ARTHUR_CG25_QUAL_APPROVED").as_deref(),
        Ok("YES")
    );
    let drex_batch: usize = std::env::var("ARTHUR_CG25_DREX_BATCH")
        .expect("qualified Drex batch")
        .parse()
        .unwrap();
    if path.exists() {
        for entry in std::fs::read_dir(&path).unwrap() {
            assert_eq!(
                entry.unwrap().file_name(),
                "credentials",
                "refuse to reuse prior profile state"
            );
        }
    }
    let id = {
        let store = NativeRuntime::acquire(&path).unwrap();
        prepare(&store, "CGv2.5 — Final Core Qualification (40 ideas)")
    };
    verify_untouched(&path, &id);
    let store = NativeRuntime::acquire(&path).unwrap();
    for table in [
        "cg2_claim_projections",
        "cg2_embeddings",
        "cg2_semantic_runs",
        "cg2_semantic_observations",
        "cg2_semantic_requests",
        "cg2_verification_attempts",
        "cg2_claim_relations",
        "cg2_relation_history",
        "cg2_evolution_jobs",
        "cg2_discovery_deltas",
        "cg25_relations",
        "cg25_reasoner_requests",
        "cg25_idea_pairs",
    ] {
        assert_eq!(
            store.query_i64_for_test(&format!("SELECT count(*) FROM {table}")),
            0,
            "{table} must start empty"
        );
    }
    assert_eq!(
        store.query_i64_for_test("PRAGMA user_version"),
        crate::storage::migrations::SCHEMA_VERSION
    );
    AiConfigStore::new(path.join("ai/config.json"))
        .set_setup_completed(true)
        .unwrap();
    std::fs::write(
        path.join("graph-diagnostic-config.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "projects": {&id: {
            "language_provider": "opencode", "unlimited": true,
            "cg25": {"concurrency": true, "pipelined": true, "pipelined_jobs": 8,
                "selective_negative_diagnostic": true, "streaming": true, "scoped_discovery": true,
                "native_segments": true, "reasoner": true, "drex_batch": drex_batch}
        }}}))
        .unwrap(),
    )
    .unwrap();
    println!("cg25_qual_project={id} sources=40 claims=0 vectors=0 decisions=0 edges=0 schema={} inference=not_started",
        crate::storage::migrations::SCHEMA_VERSION);
}
