use super::*;
use crate::graph_v2::benchmark::{load_corpus, GoldObject};
use crate::graph_v2::embedding::Batch;
use crate::graph_v2::ontology::Label;
use crate::graph_v2::project::EmbeddingIdentity;
use crate::providers::graph_embedding::OPTIONS;
use crate::recall::testing::{run, ConceptEmbedder, Lab};
use crate::storage::lineage_store::Changes;
use crate::storage::relation_store::NewRelation;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

const DEVELOPMENT: &[u8] =
    include_bytes!("../../../../../docs/architecture/cognitive-graph-v2/seed-development.json");

fn identity(index: usize) -> EmbeddingIdentity {
    OPTIONS[index].identity("2026-11-16T00:00:00Z".into())
}

struct Fixture<'a> {
    identity: EmbeddingIdentity,
    calls: AtomicUsize,
    mode: FixtureMode,
    during: Option<&'a (dyn Fn() + Send + Sync)>,
}
enum FixtureMode {
    Good,
    Dimension,
    WrongModel,
    Partial,
    Timeout,
    Unavailable,
    Pending,
}

impl Fixture<'_> {
    fn new(index: usize) -> Self {
        Self {
            identity: identity(index),
            calls: AtomicUsize::new(0),
            mode: FixtureMode::Good,
            during: None,
        }
    }
}

impl Provider for Fixture<'_> {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.identity
    }
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> crate::async_util::BoxFuture<'a, std::result::Result<Batch, Failure>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if let Some(step) = self.during {
                step();
            }
            if matches!(self.mode, FixtureMode::Pending) {
                std::future::pending::<()>().await;
            }
            if matches!(self.mode, FixtureMode::Unavailable) {
                return Err(Failure::Unavailable);
            }
            if matches!(self.mode, FixtureMode::Timeout) {
                return Err(Failure::Timeout);
            }
            let inputs = texts
                .iter()
                .enumerate()
                .map(|(i, text)| {
                    if matches!(self.mode, FixtureMode::Partial) && i == 0 {
                        return None;
                    }
                    let dims = if matches!(self.mode, FixtureMode::Dimension) {
                        1
                    } else {
                        self.identity.dimensions as usize
                    };
                    let mut vector = vec![0.0; dims];
                    for token in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                        if token.is_empty() {
                            continue;
                        }
                        let hash = sha2::Sha256::digest(token.as_bytes());
                        let coordinate = u16::from_le_bytes([hash[0], hash[1]]) as usize % dims;
                        vector[coordinate] += 1.0;
                    }
                    Some(vector)
                })
                .collect();
            Ok(Batch {
                provider: self.identity.provider.clone(),
                model: if matches!(self.mode, FixtureMode::WrongModel) {
                    "wrong".into()
                } else {
                    self.identity.model.clone()
                },
                model_revision: self.identity.revision.clone(),
                inputs,
                input_tokens: Some(texts.len() as u64),
            })
        })
    }
}

use sha2::Digest;

fn budget() -> IndexBudget {
    IndexBudget {
        max_objects: 500,
        max_requests: 1000,
        max_input_tokens: 5_000_000,
        max_cost_microusd: None,
        rate: None,
    }
}

fn index(store: &CaptureStore, project: &str, provider: &Fixture<'_>) -> Result<IndexReport> {
    run(store.reconcile_graph_index(project, "", provider, &budget(), &AtomicBool::new(false)))
}

fn seed(project: &str, lab: &Lab, entry: &GoldObject) -> (String, Vec<String>) {
    let raw = &entry.snapshot;
    let body = if raw.body.is_empty() {
        &raw.title
    } else {
        &raw.body
    };
    let object = lab.object(project, "idea", &raw.title, body);
    let input = lab.store.graph_claim_source(project, &object).unwrap();
    let mut extraction = entry.extraction.clone();
    extraction.key = input.snapshot().key.clone();
    let saved = lab
        .store
        .save_graph_claims(&input, "gold-fixture", extraction)
        .unwrap();
    (
        object,
        saved
            .extraction
            .claims
            .into_iter()
            .map(|claim| claim.id.0)
            .collect(),
    )
}

fn multi(lab: &Lab, project: &str) -> String {
    let corpus = load_corpus(DEVELOPMENT).unwrap();
    seed(project, lab, &corpus.projects[1].checkpoints[0].objects[0]).0
}

#[test]
fn graph_index_wrong_space_dimensions_partial_failure_and_retry() {
    let lab = Lab::new();
    let project = lab
        .store
        .create_graph_project("Partial", &identity(0), false)
        .unwrap();
    multi(&lab, &project.id);
    let mut provider = Fixture::new(1);
    assert!(matches!(
        index(&lab.store, &project.id, &provider),
        Err(IndexError::Failure(Failure::WrongSpace))
    ));
    assert_eq!(provider.calls.load(Ordering::Relaxed), 0);
    provider = Fixture::new(0);
    for (mode, failure) in [
        (FixtureMode::Dimension, Failure::WrongDimension),
        (FixtureMode::WrongModel, Failure::WrongSpace),
        (FixtureMode::Timeout, Failure::Timeout),
        (FixtureMode::Unavailable, Failure::Unavailable),
    ] {
        provider.mode = mode;
        assert_eq!(
            index(&lab.store, &project.id, &provider).unwrap().failures[&failure],
            6
        );
    }
    provider.mode = FixtureMode::Partial;
    let report = index(&lab.store, &project.id, &provider).unwrap();
    assert_eq!(
        (report.ready, report.failures[&Failure::PartialBatch]),
        (5, 1)
    );
    assert!(report.partial);
    provider.mode = FixtureMode::Good;
    let report = index(&lab.store, &project.id, &provider).unwrap();
    assert_eq!((report.ready, report.reused, report.requests), (6, 5, 1));
    assert_eq!(
        index(&lab.store, &project.id, &provider).unwrap().requests,
        0
    );
    for invalid in [f32::INFINITY, f32::NAN, 0.0] {
        assert_eq!(normalize(vec![invalid], 1), Err(Failure::Malformed));
    }
}

#[test]
fn graph_index_consent_revocation_archive_and_cancellation_block_publish() {
    let lab = Lab::new();
    let store = &lab.store;
    let project = store
        .create_graph_project("Cloud", &identity(2), true)
        .unwrap();
    let object = lab.object(&project.id, "note", "A topic", "A decision");
    let config = store.graph_embedding(&project.id).unwrap().unwrap();
    store
        .set_graph_embedding_state(
            &project.id,
            &config,
            false,
            crate::graph_v2::project::Availability::Unchecked,
        )
        .unwrap();
    let mut provider = Fixture::new(2);
    assert!(matches!(
        index(store, &project.id, &provider),
        Err(IndexError::Failure(Failure::ConsentDenied))
    ));
    assert_eq!(provider.calls.load(Ordering::Relaxed), 0);
    let paused = store.graph_embedding(&project.id).unwrap().unwrap();
    let configured = store
        .set_graph_embedding_state(
            &project.id,
            &paused,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    let revoke = || {
        store
            .set_graph_embedding_state(
                &project.id,
                &configured,
                false,
                crate::graph_v2::project::Availability::Unchecked,
            )
            .unwrap();
    };
    provider.during = Some(&revoke);
    assert!(matches!(
        index(store, &project.id, &provider),
        Err(IndexError::Failure(Failure::ConsentDenied))
    ));
    assert_eq!(
        store.query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
        0
    );
    let no_spend = IndexBudget {
        max_cost_microusd: Some(0),
        rate: Some(20_000),
        ..budget()
    };
    let paused = store.graph_embedding(&project.id).unwrap().unwrap();
    store
        .set_graph_embedding_state(
            &project.id,
            &paused,
            true,
            crate::graph_v2::project::Availability::Available,
        )
        .unwrap();
    provider.during = None;
    let report = run(store.reconcile_graph_index(
        &project.id,
        "",
        &provider,
        &no_spend,
        &AtomicBool::new(false),
    ))
    .unwrap();
    assert!(
        report.partial && report.requests == 0 && report.failures.contains_key(&Failure::Budget)
    );
    let archive = || {
        store.archive_project(&project.id).unwrap();
    };
    provider.during = Some(&archive);
    assert!(matches!(
        index(store, &project.id, &provider),
        Err(IndexError::Project(ProjectError::ProjectArchived))
    ));
    assert!(store
        .discover_graph_candidates(
            &project.id,
            &object,
            &Policy::default(),
            &AtomicBool::new(false)
        )
        .is_err());
    store.restore_project(&project.id).unwrap();
    let stop = AtomicBool::new(false);
    let interrupt = || stop.store(true, Ordering::Relaxed);
    provider.during = Some(&interrupt);
    provider.mode = FixtureMode::Pending;
    assert!(matches!(
        run(store.reconcile_graph_index(&project.id, "", &provider, &budget(), &stop)),
        Err(IndexError::Failure(Failure::Interrupted))
    ));
    assert_eq!(
        store.query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
        0
    );
}

#[test]
fn graph_index_rejects_late_revision_and_membership_results() {
    let lab = Lab::new();
    let store = &lab.store;
    let source = store
        .create_graph_project("Source", &identity(0), false)
        .unwrap();
    let destination = store
        .create_graph_project("Destination", &identity(1), false)
        .unwrap();
    let object = lab.object(&source.id, "idea", "Before", "Body before revision");
    let mut provider = Fixture::new(0);
    let edit = || {
        store
            .update_object(
                &object,
                Changes {
                    body: Some("Body after revision".into()),
                    ..Default::default()
                },
            )
            .unwrap();
    };
    provider.during = Some(&edit);
    assert!(matches!(
        index(store, &source.id, &provider),
        Err(IndexError::Failure(Failure::Stale))
    ));
    let away_back = || {
        store
            .move_knowledge_object(&object, &destination.id)
            .unwrap();
        store.move_knowledge_object(&object, &source.id).unwrap();
    };
    provider.during = Some(&away_back);
    assert!(matches!(
        index(store, &source.id, &provider),
        Err(IndexError::Failure(Failure::Stale))
    ));
    assert_eq!(
        store.query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
        0
    );
    provider.during = None;
    assert_eq!(index(store, &source.id, &provider).unwrap().ready, 1);
    store
        .move_knowledge_object(&object, &destination.id)
        .unwrap();
    assert_eq!(
        store.query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
        0
    );
    assert!(store
        .discover_graph_candidates(
            &source.id,
            &object,
            &Policy::default(),
            &AtomicBool::new(false)
        )
        .is_err());
    assert_eq!(
        index(store, &destination.id, &Fixture::new(1))
            .unwrap()
            .ready,
        1
    );
    assert_eq!(
        store.query_i64_for_test("SELECT dimensions FROM cg2_embeddings"),
        2560
    );
}

#[test]
fn graph_index_reopens_repairs_corruption_and_rolls_back_interrupted_batches() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("graph-p2.db");
    let project_id = {
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        let project = lab
            .store
            .create_graph_project("Reopen", &identity(0), false)
            .unwrap();
        multi(&lab, &project.id);
        let events = lab
            .store
            .query_i64_for_test("SELECT count(*) FROM sync_bundles");
        lab.store.execute_sql_for_test(
            "CREATE TEMP TRIGGER abort_claim_vector BEFORE INSERT ON cg2_embeddings
            WHEN NEW.claim_id<>'' BEGIN SELECT RAISE(ABORT,'fixture index fault'); END;",
        );
        assert!(index(&lab.store, &project.id, &Fixture::new(0)).is_err());
        assert_eq!(
            lab.store
                .query_i64_for_test("SELECT count(*) FROM cg2_embeddings"),
            0
        );
        lab.store
            .execute_sql_for_test("DROP TRIGGER abort_claim_vector");
        assert_eq!(
            index(&lab.store, &project.id, &Fixture::new(0))
                .unwrap()
                .ready,
            6
        );
        assert_eq!(
            lab.store
                .query_i64_for_test("SELECT count(*) FROM sync_bundles"),
            events
        );
        project.id
    };
    let store = CaptureStore::open(&path).unwrap();
    assert_eq!(
        index(&store, &project_id, &Fixture::new(0))
            .unwrap()
            .requests,
        0
    );
    store.execute_sql_for_test(
        "UPDATE cg2_embeddings SET vector=zeroblob(dimensions*4) WHERE claim_id=''",
    );
    let repaired = index(&store, &project_id, &Fixture::new(0)).unwrap();
    assert_eq!(
        (repaired.ready, repaired.reused, repaired.requests),
        (6, 5, 1)
    );
}

#[test]
fn graph_discovery_isolated_lexical_and_bounded_graph_signals_work_without_vectors() {
    let lab = Lab::new();
    let store = &lab.store;
    let project = store
        .create_graph_project("Discover", &identity(2), true)
        .unwrap();
    let config = store.graph_embedding(&project.id).unwrap().unwrap();
    store
        .set_graph_embedding_state(
            &project.id,
            &config,
            false,
            crate::graph_v2::project::Availability::Unchecked,
        )
        .unwrap();
    let a = lab.object(
        &project.id,
        "idea",
        "Граф",
        "Ако кешът е студен, не изпращай Graph_ID.",
    );
    let b = lab.object(
        &project.id,
        "idea",
        "Identifier",
        "Graph_ID се запазва при retry.",
    );
    let c = lab.object(
        &project.id,
        "idea",
        "Unrelated locale",
        "A different label for a mock item.",
    );
    let other = store.create_project("Separate project").unwrap();
    let distant = lab.object(
        &other.id,
        "idea",
        "Граф",
        "Ако кешът е студен, не изпращай Graph_ID.",
    );
    for (left, right) in [(&a, &b), (&b, &c), (&a, &distant)] {
        store
            .create_relation(
                NewRelation {
                    kind: "depends_on".into(),
                    source_object_id: left.clone(),
                    target_object_id: right.clone(),
                },
                "user",
            )
            .unwrap();
    }
    let policy = Policy {
        exhaustive_objects: 0,
        ..Default::default()
    };
    let search = store
        .discover_graph_candidates(&project.id, &a, &policy, &AtomicBool::new(false))
        .unwrap();
    assert!(search.partial_claims);
    assert_eq!(search.missing_vectors, 3);
    assert_eq!(search.candidates.len(), 2);
    let find = |id: &str| {
        search
            .candidates
            .iter()
            .find(|candidate| candidate.pair.other.object == id)
            .unwrap()
    };
    assert!(find(&b)
        .channels
        .contains_key(&retrieval::Channel::LexicalObject));
    assert_eq!(find(&c).channels.get(&retrieval::Channel::Graph), Some(&2));
    assert!(search
        .candidates
        .iter()
        .all(|item| item.pair.other.object != distant && item.pair.other.object != a));
    store
        .update_object(
            &b,
            Changes {
                title: Some("Title replaced".into()),
                body: Some("Content changed.".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let updated = store
        .discover_graph_candidates(&project.id, &a, &policy, &AtomicBool::new(false))
        .unwrap();
    assert_eq!(updated.channel_hits[&retrieval::Channel::LexicalObject], 0);
}

fn recall_fixture(dir: &std::path::Path) -> crate::recall::RecallService {
    crate::recall::RecallService::new(
        Arc::new(ConceptEmbedder::new(64, &[])),
        Arc::new(crate::recall::settings::SemanticSettings::new(
            dir.join("recall.json"),
        )),
    )
}

#[derive(Default, serde::Serialize)]
struct RetrievalTally {
    object_hits_at_5: usize,
    object_hits_at_12: usize,
    object_hits_at_50: usize,
    claim_hits_at_5: usize,
    claim_hits_at_12: usize,
    claim_hits_at_50: usize,
    object_found: usize,
    claim_found: usize,
    total: usize,
    eligible_claims: usize,
}

impl RetrievalTally {
    fn record(&mut self, object: Option<usize>, claim: Option<usize>, claim_channel: bool) {
        self.total += 1;
        self.eligible_claims += usize::from(claim_channel);
        self.object_found += usize::from(object.is_some());
        self.claim_found += usize::from(claim.is_some());
        self.object_hits_at_5 += usize::from(object.is_some_and(|rank| rank <= 5));
        self.object_hits_at_12 += usize::from(object.is_some_and(|rank| rank <= 12));
        self.object_hits_at_50 += usize::from(object.is_some_and(|rank| rank <= 50));
        self.claim_hits_at_5 += usize::from(claim.is_some_and(|rank| rank <= 5));
        self.claim_hits_at_12 += usize::from(claim.is_some_and(|rank| rank <= 12));
        self.claim_hits_at_50 += usize::from(claim.is_some_and(|rank| rank <= 50));
    }
}

fn positions(
    discovery: &Discovery,
    other: &str,
    focus_claim: &str,
    other_claim: &str,
) -> (Option<usize>, Option<usize>) {
    let mut unique = BTreeSet::new();
    let mut object_position = None;
    let mut claim_position = None;
    let mut claim_rank = 0;
    for candidate in &discovery.candidates {
        let pair = &candidate.pair;
        if unique.insert(pair.other.object.as_str()) && pair.other.object == other {
            object_position = Some(unique.len());
        }
        if pair.focus.claim.is_some() {
            claim_rank += 1;
            if pair.focus.claim.as_deref() == Some(focus_claim)
                && pair.other.claim.as_deref() == Some(other_claim)
            {
                claim_position = Some(claim_rank);
            }
        }
    }
    (object_position, claim_position)
}

#[test]
fn graph_retrieval_development_benchmark() {
    let corpus = load_corpus(DEVELOPMENT).unwrap();
    assert_eq!(corpus.split, crate::graph_v2::benchmark::Split::Development);
    let temp = tempfile::tempdir().unwrap();
    let recall = recall_fixture(temp.path());
    let zero = AtomicBool::new(false);
    let mut groups = BTreeMap::<String, BTreeMap<String, RetrievalTally>>::new();
    let mut requests = 0;
    let mut vector_bytes = 0;
    let modes = [
        ("semantic_object", [1., 0., 0., 0., 0.]),
        ("semantic_claim", [0., 1., 0., 0., 0.]),
        ("bm25_object", [0., 0., 1., 0., 0.]),
        ("bm25_claim", [0., 0., 0., 1., 0.]),
        ("graph", [0., 0., 0., 0., 1.]),
        ("fused", [1.; 5]),
        ("lexical_weighted", [0.5, 0.5, 2., 2., 1.]),
        ("initial_only", [1.; 5]),
        ("exhaustive", [1.; 5]),
    ];
    for checkpoint in corpus
        .projects
        .iter()
        .flat_map(|project| &project.checkpoints)
    {
        let lab = Lab::new();
        let project = lab
            .store
            .create_graph_project(&checkpoint.id, &identity(0), false)
            .unwrap();
        let mut mapping = BTreeMap::new();
        for object in &checkpoint.objects {
            let (id, claims) = seed(&project.id, &lab, object);
            for (fixture, native) in object.extraction.claims.iter().zip(claims) {
                mapping.insert(fixture.id.clone(), (id.clone(), native));
            }
        }
        let report = index(&lab.store, &project.id, &Fixture::new(0)).unwrap();
        requests += report.requests;
        vector_bytes += lab
            .store
            .query_i64_for_test("SELECT COALESCE(sum(length(vector)),0) FROM cg2_embeddings");
        for annotation in &checkpoint.pairs {
            let Label::Relation { kind, .. } = annotation.gold else {
                continue;
            };
            let (focus, a) = &mapping[&annotation.pair.a];
            let (target, b) = &mapping[&annotation.pair.b];
            let kind = serde_json::to_value(kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned();
            let v1_focus = lab.store.get_knowledge_object(focus).unwrap().unwrap();
            let v1 = run(crate::graph::discover::discover(
                &lab.store,
                &recall,
                &v1_focus,
                &project.id,
            ))
            .unwrap();
            let rank = v1
                .candidates
                .iter()
                .position(|obj| obj.id == *target)
                .map(|rank| rank + 1);
            for subset in ["all", &kind] {
                groups
                    .entry("v1_object_recall_off".into())
                    .or_default()
                    .entry(subset.into())
                    .or_default()
                    .record(rank, None, false);
            }
            for (mode, weights) in modes {
                let maximum = if mode == "initial_only" { 2 } else { 120 };
                let policy = Policy {
                    weights,
                    minimum: 1,
                    initial: 2,
                    maximum,
                    channel_quota: 1,
                    exhaustive_objects: if mode == "exhaustive" { 10 } else { 0 },
                    ..Default::default()
                };
                let result = lab
                    .store
                    .discover_graph_candidates(&project.id, focus, &policy, &zero)
                    .unwrap();
                let (object, claim) = positions(&result, target, a, b);
                for subset in ["all", &kind] {
                    groups
                        .entry(mode.into())
                        .or_default()
                        .entry(subset.into())
                        .or_default()
                        .record(object, claim, true);
                }
            }
        }
    }
    assert_eq!(
        groups["exhaustive"]["all"].claim_found,
        groups["exhaustive"]["all"].total
    );
    assert_eq!(
        groups["v1_object_recall_off"]["all"].object_found,
        groups["v1_object_recall_off"]["all"].total
    );
    println!(
        "CG2_DEVELOPMENT {}",
        serde_json::json!({
            "dataset":"cg2-seed-development-1.0.0","sha256":digest(DEVELOPMENT),"vectors":"1024d token-hash fixture",
            "fixture_requests":requests,"billable_usd":0,"vector_payload_bytes":vector_bytes,"metrics":groups
        })
    );
}

#[test]
fn graph_retrieval_scaling_and_adaptive_expansion_benchmark() {
    let temp = tempfile::tempdir().unwrap();
    let recall = recall_fixture(temp.path());
    let zero = AtomicBool::new(false);
    for count in [32, 96, 240] {
        let lab = Lab::new();
        let project = lab
            .store
            .create_graph_project("Release approval", &identity(0), false)
            .unwrap();
        let target = lab.object(
            &project.id,
            "idea",
            "External review",
            "The auditor records Permit_417 after safety approval.",
        );
        let focus = lab.object(
            &project.id,
            "idea",
            "Release blocked",
            "Do not release the product until the auditor records Permit_417.",
        );
        let bridge = lab.object(
            &project.id,
            "idea",
            "Project directory",
            "This folder groups work by reviewer.",
        );
        for i in 0..count - 3 {
            lab.object(&project.id,"note",&format!("Release exercise {i}"),
                &format!("Release the demo product. The author records Practice_{i} after the audit example."));
        }
        for (left, right) in [(&focus, &bridge), (&bridge, &target)] {
            lab.store
                .create_relation(
                    NewRelation {
                        kind: "related_to".into(),
                        source_object_id: left.clone(),
                        target_object_id: right.clone(),
                    },
                    "user",
                )
                .unwrap();
        }
        let start = std::time::Instant::now();
        let stats = index(&lab.store, &project.id, &Fixture::new(0)).unwrap();
        let index_ms = start.elapsed().as_millis();
        let archived_bytes = lab
            .store
            .query_i64_for_test("SELECT COALESCE(sum(length(vector)),0) FROM cg2_embeddings");
        let page_bytes = lab.store.query_i64_for_test("SELECT (SELECT page_count FROM pragma_page_count)*(SELECT page_size FROM pragma_page_size)");
        let policy = Policy {
            minimum: 2,
            initial: 3,
            maximum: 40,
            channel_quota: 0,
            exhaustive_objects: 0,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let search = lab
            .store
            .discover_graph_candidates(&project.id, &focus, &policy, &zero)
            .unwrap();
        let search_ms = start.elapsed().as_micros();
        let initial = lab
            .store
            .discover_graph_candidates(
                &project.id,
                &focus,
                &Policy {
                    maximum: 3,
                    ..policy.clone()
                },
                &zero,
            )
            .unwrap();
        let v1_focus = lab.store.get_knowledge_object(&focus).unwrap().unwrap();
        let v1 = run(crate::graph::discover::discover(
            &lab.store,
            &recall,
            &v1_focus,
            &project.id,
        ))
        .unwrap();
        let rank = |search: &Discovery| {
            search
                .candidates
                .iter()
                .position(|candidate| candidate.pair.other.object == target)
                .map(|index| index + 1)
        };
        assert_eq!(stats.ready, count);
        assert!(search.final_budget > initial.final_budget);
        assert!(rank(&search).is_some());
        assert!(search
            .candidates
            .iter()
            .any(|c| c.pair.other.object == target
                && c.channels.contains_key(&retrieval::Channel::Graph)));
        assert!(initial.partial_budget);
        println!(
            "CG2_SCALE {}",
            serde_json::json!({
                "objects":count,"snapshot_index_ms":index_ms,"query_micros":search_ms,"vector_payload_bytes":archived_bytes,
                "database_page_bytes":page_bytes,"fixture_requests":stats.requests,"billable_usd":0,
                "initial_rank":rank(&initial),"expanded_rank":rank(&search),"expanded_budget":search.final_budget,
                "v1_rank":v1.candidates.iter().position(|object| object.id==target).map(|index| index+1),
                "channels":search.channel_hits,
            })
        );
    }
}

#[test]
fn graph_index_empty_search_and_corrupt_claims_have_distinct_coverage() {
    let lab = Lab::new();
    let provider = Fixture::new(0);
    let stop = AtomicBool::new(false);
    let project = lab
        .store
        .create_graph_project("No eligible candidates", &identity(0), false)
        .unwrap();
    assert_eq!(
        index(&lab.store, &project.id, &provider).unwrap().requests,
        0
    );
    assert!(matches!(
        index(
            &lab.store,
            super::super::migrations::INBOX_PROJECT_ID,
            &provider
        ),
        Err(IndexError::Project(ProjectError::GraphPaused))
    ));
    let corpus = load_corpus(DEVELOPMENT).unwrap();
    let question = &corpus.projects[1].checkpoints[0].objects[2];
    let (focus, claims) = seed(&project.id, &lab, question);
    assert!(claims.is_empty());
    let before = lab
        .store
        .discover_graph_candidates(&project.id, &focus, &Policy::default(), &stop)
        .unwrap();
    assert!(before.candidates.is_empty() && !before.partial_claims && before.missing_vectors == 1);
    assert_eq!(index(&lab.store, &project.id, &provider).unwrap().ready, 1);
    let complete = lab
        .store
        .discover_graph_candidates(&project.id, &focus, &Policy::default(), &stop)
        .unwrap();
    assert!(
        complete.candidates.is_empty() && !complete.partial_claims && complete.missing_vectors == 0
    );
    let another = multi(&lab, &project.id);
    let connection = lab.store.connection.lock().unwrap();
    connection
        .execute(
            "UPDATE cg2_claim_projections
       SET payload=json_set(payload,'$.claims[0].anchors[0].quote','tampered')
       WHERE object_id=?1",
            [another],
        )
        .unwrap();
    drop(connection);
    let degraded = lab
        .store
        .discover_graph_candidates(&project.id, &focus, &Policy::default(), &stop)
        .unwrap();
    assert!(degraded.partial_claims);
    assert!(degraded
        .candidates
        .iter()
        .all(|candidate| candidate.pair.other.claim.is_none()));
}

#[test]
fn graph_index_migration_fault_does_not_install_partial_schema() {
    let mut connection = Connection::open_in_memory().unwrap();
    let migrations = super::super::migrations::STEPS;
    super::super::migrations::migrate_with(&mut connection, &migrations[..13]).unwrap();
    assert!(super::super::migrations::migrate_with_fault_for_test(
        &mut connection,
        &migrations,
        14,
        super::super::migrations::MigrationFaultPoint::AfterVersionBump
    )
    .is_err());
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 13);
    let tables: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='cg2_embeddings'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    super::super::migrations::migrate_with(&mut connection, &migrations).unwrap();
    let tables: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='cg2_embeddings'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 1);
}
