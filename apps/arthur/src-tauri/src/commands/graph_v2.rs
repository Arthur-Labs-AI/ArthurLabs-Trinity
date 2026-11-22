use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::State;

use crate::{
    async_util::BoxFuture,
    graph_v2::{
        claims::{ClaimExtractor, Extraction, ExtractionFailure, Snapshot},
        classification::{
            self, Completion, Descriptor, Policy, Provider, ProviderFailure, Request,
            APP_DIAGNOSTIC_ROUTING,
        },
    },
    providers::{ai::AiService, graph_app::Providers, graph_embeddings_http::OpenAiGraph},
    runtime::RuntimeHandle,
    storage::{
        graph_v2_app::{AppResult, GraphPage, Relation},
        graph_v2_evolution::{Pipeline, Progress},
        graph_v2_index::IndexBudget,
    },
};

const STEPS: u32 = 8;
const STEP_HOLD: u64 = 120_000;
const MAX_TOTAL: u64 = 5_000_000;
const BUDGET: &str = "graph_diagnostic_budget_exhausted";
const OVERSPEND: &str = "graph_accounting_overrun";
const STORAGE: &str = "graph_storage_unavailable";

/// Append-only application diagnostic reservations. The Phase 2A ledger belongs
/// to its own harness. Application reservations are never released or reused.
fn ledger(root: &Path) -> AppResult<Connection> {
    let db = Connection::open(root.join("graph-diagnostic-spend.sqlite")).map_err(|_| STORAGE)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS holds (
        id TEXT PRIMARY KEY, reserved INTEGER NOT NULL CHECK(reserved >= 0)
    ) STRICT;",
    )
    .map_err(|_| STORAGE)?;
    Ok(db)
}

fn held(root: &Path) -> AppResult<u64> {
    ledger(root)?
        .query_row("SELECT coalesce(sum(reserved),0) FROM holds", [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|_| STORAGE)
        .and_then(|n| u64::try_from(n).map_err(|_| STORAGE))
}

fn frozen(root: &Path) -> AppResult<bool> {
    ledger(root)?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM holds WHERE id='overrun')",
            [],
            |row| row.get(0),
        )
        .map_err(|_| STORAGE)
}

fn freeze(root: &Path) -> AppResult<()> {
    ledger(root)?
        .execute("INSERT OR IGNORE INTO holds VALUES('overrun',0)", [])
        .map(|_| ())
        .map_err(|_| STORAGE)
}

fn reserve(root: &Path, id: &str, amount: u64) -> AppResult<()> {
    let mut db = ledger(root)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| STORAGE)?;
    let frozen: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM holds WHERE id='overrun')",
            [],
            |row| row.get(0),
        )
        .map_err(|_| STORAGE)?;
    if frozen {
        return Err(OVERSPEND);
    }
    let used: i64 = tx
        .query_row("SELECT coalesce(sum(reserved),0) FROM holds", [], |r| {
            r.get(0)
        })
        .map_err(|_| STORAGE)?;
    if used.saturating_add(amount as i64) > MAX_TOTAL as i64 {
        return Err(BUDGET);
    }
    let inserted = tx
        .execute(
            "INSERT OR IGNORE INTO holds VALUES(?1,?2)",
            params![id, amount as i64],
        )
        .map_err(|_| STORAGE)?;
    if inserted != 1 {
        return Err("graph_attempt_already_reserved");
    }
    tx.commit().map_err(|_| STORAGE)
}

struct HeldExtraction<'a> {
    inner: &'a dyn ClaimExtractor,
    store: &'a RuntimeHandle,
    stop: &'a AtomicBool,
}
impl ClaimExtractor for HeldExtraction<'_> {
    fn version(&self) -> &str {
        self.inner.version()
    }
    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> BoxFuture<'a, Result<Extraction, ExtractionFailure>> {
        Box::pin(async move {
            let key = &snapshot.key;
            let current = self
                .store
                .graph_claim_source(&key.project.0, &key.object.0)
                .map_err(|_| ExtractionFailure::Unavailable)?;
            if self.stop.load(Ordering::Acquire) || current.snapshot().key != *key {
                return Err(ExtractionFailure::Unavailable);
            }
            let id = classification::fingerprint(&("p1", self.version(), key));
            // The step already holds the monetary cap. This marker prevents resending an
            // interrupted extraction on the same immutable source revision.
            reserve(self.store.data_root(), &id, 0).map_err(|_| ExtractionFailure::Unavailable)?;
            self.inner.extract(snapshot).await
        })
    }
}

struct ObservedS2<'a> {
    provider: &'a dyn Provider,
    notify: &'a (dyn Fn(&'static str) + Sync),
}

impl Provider for ObservedS2<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.provider.descriptor()
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> BoxFuture<'a, Result<Completion, ProviderFailure>> {
        (self.notify)("escalating");
        self.provider.classify(request)
    }
}

#[derive(Default, Clone)]
pub(crate) struct Controller(Arc<Mutex<BTreeMap<String, Job>>>);
struct Job {
    stop: Arc<AtomicBool>,
    running: bool,
    phase: &'static str,
    error: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Processing {
    enrolled: bool,
    running: bool,
    phase: Option<&'static str>,
    error: Option<&'static str>,
    openai_configured: bool,
    drex_configured: bool,
    embedding_ready: bool,
    max_run_microusd: u64,
    remaining_microusd: u64,
    progress: Option<Progress>,
}

#[tauri::command]
pub fn cg2_graph(
    store: State<'_, RuntimeHandle>,
    project_id: String,
    nodes_after: Option<String>,
    relations_after: Option<String>,
) -> AppResult<GraphPage> {
    store.app_graph_page(
        &project_id,
        nodes_after.as_deref(),
        relations_after.as_deref(),
    )
}

#[tauri::command]
pub fn cg2_history(
    store: State<'_, RuntimeHandle>,
    project_id: String,
    relation_id: String,
    before: Option<i64>,
) -> AppResult<Vec<Relation>> {
    store.app_graph_history(&project_id, &relation_id, before)
}

#[tauri::command]
pub fn cg2_processing(
    store: State<'_, RuntimeHandle>,
    jobs: State<'_, Controller>,
    ai: State<'_, Arc<AiService>>,
    project_id: String,
) -> AppResult<Processing> {
    let enrolled = store.app_graph_enrolled(&project_id)?;
    let embedding_ready = store
        .graph_embedding(&project_id)
        .map_err(|_| STORAGE)?
        .is_some_and(|cfg| {
            cfg.cloud_consent
                && crate::providers::graph_embedding::locked_option(&cfg.identity).is_some()
        });
    let (running, phase, error) = jobs
        .0
        .lock()
        .map_err(|_| STORAGE)?
        .get(&project_id)
        .map(|job| (job.running, Some(job.phase), job.error))
        .unwrap_or((false, None, None));
    let halted = frozen(store.data_root())? || store.app_graph_has_overrun()?;
    Ok(Processing {
        enrolled,
        running,
        phase,
        error: error.or_else(|| halted.then_some(OVERSPEND)),
        embedding_ready,
        openai_configured: ai.has_credential("openai").unwrap_or(false),
        drex_configured: ai.drex_credential().api_key().is_some(),
        max_run_microusd: STEP_HOLD * u64::from(STEPS),
        remaining_microusd: if halted {
            0
        } else {
            MAX_TOTAL.saturating_sub(held(store.data_root())?)
        },
        progress: enrolled
            .then(|| store.evolution_progress(&project_id))
            .transpose()
            .map_err(|_| STORAGE)?,
    })
}

#[tauri::command]
pub fn cg2_configure_drex(ai: State<'_, Arc<AiService>>, secret: Option<String>) -> AppResult<()> {
    ai.configure_drex(secret.as_deref())
        .map_err(|_| "graph_credential_not_saved")
}

#[tauri::command]
pub fn cg2_start(
    store: State<'_, RuntimeHandle>,
    jobs: State<'_, Controller>,
    ai: State<'_, Arc<AiService>>,
    project_id: String,
    consent: bool,
    retry_object: Option<String>,
) -> AppResult<()> {
    if !consent {
        return Err("graph_consent_required");
    }
    store.app_graph_access(&project_id)?;
    if !ai.has_credential("openai").unwrap_or(false) || ai.drex_credential().api_key().is_none() {
        return Err("graph_credentials_required");
    }
    let config = store
        .graph_embedding(&project_id)
        .map_err(|_| STORAGE)?
        .filter(|cfg| cfg.cloud_consent)
        .ok_or("graph_embedding_consent_required")?;
    let embedding = OpenAiGraph::for_project(&ai, &config.identity)
        .map_err(|_| "graph_embedding_unavailable")?;
    let providers = Providers::new(&ai).map_err(|_| "graph_providers_unavailable")?;
    let mut active = jobs.0.lock().map_err(|_| STORAGE)?;
    if active.values().any(|job| job.running) {
        return Err("graph_analysis_already_running");
    }
    if frozen(store.data_root())? || store.app_graph_has_overrun()? {
        return Err(OVERSPEND);
    }
    if held(store.data_root())?.saturating_add(STEP_HOLD) > MAX_TOTAL {
        return Err(BUDGET);
    }
    store.enroll_evolution(&project_id).map_err(|_| STORAGE)?;
    store.recover_evolution(&project_id).map_err(|_| STORAGE)?;
    if let Some(object) = retry_object {
        if !store
            .retry_evolution(&project_id, &object)
            .map_err(|_| STORAGE)?
        {
            return Err("graph_retry_unavailable");
        }
    }
    store.grant_app_graph(&project_id, true)?;
    let stop = Arc::new(AtomicBool::new(false));
    active.insert(
        project_id.clone(),
        Job {
            stop: stop.clone(),
            running: true,
            phase: "queued",
            error: None,
        },
    );
    drop(active);

    let jobs = jobs.inner().clone();
    let store = store.inner().clone();
    tauri::async_runtime::spawn(async move {
        let stage = |phase| {
            if let Ok(mut active) = jobs.0.lock() {
                if let Some(job) = active.get_mut(&project_id) {
                    job.phase = phase;
                }
            }
        };
        let extractor = HeldExtraction {
            inner: &providers.extractor,
            store: &store,
            stop: &stop,
        };
        let policy = Policy {
            version: APP_DIAGNOSTIC_ROUTING.into(),
            seed: 2041,
            audit_ppm: BTreeMap::from([("routine".into(), 50_000)]),
            high_risk: BTreeSet::new(),
            calibration: None,
            previous_error_claims: BTreeSet::new(),
            max_requests: 64,
            max_tokens: 1_000_000,
            max_cost_microusd: 100_000,
            max_retries: 0,
        };
        let two = ObservedS2 {
            provider: &providers.two,
            notify: &stage,
        };
        let pipeline = Pipeline {
            notices: None,
            extractor: Some(&extractor),
            one: &providers.one,
            two: &two,
            verifier: Some(&providers.verifier),
            embedding: Some(&embedding),
            semantic: &policy,
            retrieval: &Default::default(),
            stage: Some(&stage),
            cloud_index: Some(IndexBudget {
                max_objects: 1,
                max_requests: 2,
                max_input_tokens: 24_576,
                max_cost_microusd: Some(10_000),
                rate: Some(130_000),
            }),
        };
        let mut outcome = "paused";
        let mut error = None;
        for _ in 0..STEPS {
            if stop.load(Ordering::Acquire) {
                outcome = "cancelled";
                break;
            }
            let ready = match store.app_graph_has_work(
                &project_id,
                time::OffsetDateTime::now_utc().unix_timestamp(),
            ) {
                Ok(ready) => ready,
                Err(code) => {
                    outcome = "failed";
                    error = Some(code);
                    break;
                }
            };
            if !ready {
                break;
            }
            if let Err(code) = reserve(
                store.data_root(),
                &uuid::Uuid::new_v4().to_string(),
                STEP_HOLD,
            ) {
                outcome = "failed";
                error = Some(code);
                break;
            }
            match store
                .step_evolution(
                    &project_id,
                    time::OffsetDateTime::now_utc().unix_timestamp(),
                    &pipeline,
                    &stop,
                )
                .await
            {
                Ok(None) => break,
                Ok(Some(_)) => {
                    let halt = store.app_graph_has_overrun();
                    if providers.overrun.load(Ordering::Acquire) || halt == Ok(true) {
                        let archived = freeze(store.data_root());
                        outcome = "failed";
                        error = Some(archived.err().unwrap_or(OVERSPEND));
                        break;
                    }
                    if halt.is_err() {
                        outcome = "failed";
                        error = Some(STORAGE);
                        break;
                    }
                }
                Err(_) => {
                    outcome = "failed";
                    error = Some(STORAGE);
                    break;
                }
            }
        }
        if stop.load(Ordering::Acquire) {
            outcome = "cancelled";
        }
        if error.is_none()
            && outcome == "paused"
            && store.app_graph_current_incomplete(&project_id) == Ok(false)
        {
            outcome = "completed";
        }
        if let Ok(mut active) = jobs.0.lock() {
            if let Some(job) = active.get_mut(&project_id) {
                job.running = false;
                job.phase = outcome;
                job.error = error;
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn cg2_cancel(
    store: State<'_, RuntimeHandle>,
    jobs: State<'_, Controller>,
    project_id: String,
) -> AppResult<()> {
    store.app_graph_access(&project_id)?;
    let mut active = jobs.0.lock().map_err(|_| STORAGE)?;
    if let Some(job) = active.get_mut(&project_id).filter(|job| job.running) {
        job.stop.store(true, Ordering::Release);
        job.phase = "cancelling";
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_application_spend_reservations_survive_reopen_and_refuse_duplicates() {
        let root = tempfile::tempdir().unwrap();
        reserve(root.path(), "step-1", MAX_TOTAL - STEP_HOLD).unwrap();
        reserve(root.path(), "p1-revision", 0).unwrap();
        assert_eq!(
            reserve(root.path(), "p1-revision", 0),
            Err("graph_attempt_already_reserved")
        );
        reserve(root.path(), "step-2", STEP_HOLD).unwrap();
        assert_eq!(held(root.path()), Ok(MAX_TOTAL));
        assert_eq!(reserve(root.path(), "step-3", STEP_HOLD), Err(BUDGET));
        freeze(root.path()).unwrap();
        assert_eq!(reserve(root.path(), "step-4", 0), Err(OVERSPEND));
    }
}
