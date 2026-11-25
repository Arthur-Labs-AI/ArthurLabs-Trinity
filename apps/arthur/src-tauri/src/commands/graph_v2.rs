use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::State;

use crate::providers::graph_app::{CAPPED_MUSE_EXTRACTOR, MUSE_EXTRACTOR};
use crate::{
    async_util::BoxFuture,
    graph_v2::{
        app_usage::{self, StepUsage},
        claims::{ClaimExtractor, Extraction, ExtractionFailure, Snapshot},
        classification::{
            self, Completion, Descriptor, Policy, Provider, ProviderFailure, Request,
            APP_DIAGNOSTIC_ROUTING,
        },
        embedding,
    },
    providers::{ai::AiService, graph_app::Providers, graph_embeddings_http::OpenAiGraph},
    runtime::RuntimeHandle,
    storage::{
        graph_v2_app::{AppResult, GraphPage, Relation},
        graph_v2_evolution::{Pipeline, Progress},
        graph_v2_index::IndexBudget,
    },
};

// CGv2 has a frozen provider composition independent of general chat settings.
const GRAPH_LANGUAGE_PROVIDER: &str = "openai";

const EMBEDDING_RATE: u64 = 20_000;
const STEPS_PER_BATCH: u32 = 8;
const STEP_PRICED_REQUESTS: u32 = 128;
const STEP_HOLD: u64 = 120_000;
const MAX_TOTAL: u64 = 5_000_000;
const BUDGET: &str = "graph_diagnostic_budget_exhausted";
const OVERSPEND: &str = "graph_accounting_overrun";
const STORAGE: &str = "graph_storage_unavailable";

/// Local owner configuration is scoped to exact project identities. GUI cloud
/// consent is still required for every explicit run; unrelated projects keep defaults.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DiagnosticConfig {
    pub version: u8,
    pub projects: BTreeMap<String, ProjectExecution>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectExecution {
    pub language_provider: String,
    pub unlimited: bool,
    /// CGv2.5 Phase 0 owner flags. Absent means the historical serial path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cg25: Option<Phase0Flags>,
}
/// Every Phase 0 behaviour is off unless the owner enables it per project.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Phase0Flags {
    /// Provider-aware concurrent dispatch with streaming verification.
    #[serde(default)]
    pub concurrency: bool,
    /// Versioned diagnostic selective-negative routing (Muse composition only).
    #[serde(default)]
    pub selective_negative_diagnostic: bool,
    /// Phase 0b cross-source pipeline: several source jobs at once, sharing
    /// the provider-aware limiter. Implies `concurrency`.
    #[serde(default)]
    pub pipelined: bool,
    /// Concurrent source jobs for the pipeline (default 4, at most 16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipelined_jobs: Option<usize>,
    /// CGv2.5 Phase 1a: streaming S1 -> S2 inside a run.
    #[serde(default)]
    pub streaming: bool,
    /// CGv2.5 Phase 1a: affected-neighborhood discovery.
    #[serde(default)]
    pub scoped_discovery: bool,
    /// CGv2.5 Phase 1b: deterministic native segmentation replaces the
    /// generative P1 extractor on the critical path (no P1 provider slot).
    #[serde(default)]
    pub native_segments: bool,
    /// CGv2.5 Phase 1c: escalated idea pairs go to the unified evidence
    /// reasoner instead of S2 + P4 (requires `native_segments`).
    #[serde(default)]
    pub reasoner: bool,
    /// CGv2.5: Drex claim pairs per classification request (default 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drex_batch: Option<usize>,
    /// Reasoner contract: 2 by default (qualified in the semantic
    /// remediation campaign); 1 is the rollback to the run-2 contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoner_contract: Option<u8>,
    /// Partners per reasoner request (1..=4; default 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoner_batch: Option<usize>,
}
impl Phase0Flags {
    /// Concurrent source jobs in the Phase 0b pipeline.
    pub(crate) const PIPELINED_JOBS: usize = 4;
    /// Largest Drex batch the qualification probe may select.
    pub(crate) const MAX_DREX_BATCH: usize = 8;

    pub(crate) fn schedule(&self, muse: bool) -> crate::graph_v2_concurrency::Schedule {
        use crate::graph_v2_concurrency::{ProviderLimiter, Schedule};
        let mut schedule = if self.pipelined {
            Schedule::pipelined(
                ProviderLimiter::phase0(),
                self.pipelined_jobs
                    .unwrap_or(Self::PIPELINED_JOBS)
                    .clamp(1, 16),
                if muse { "opencode" } else { "openai" },
                "openai",
            )
        } else {
            Schedule::with_limiter(self.limiter())
        };
        schedule.streaming = self.streaming;
        schedule.scoped_discovery = self.scoped_discovery;
        if self.native_segments {
            schedule.extraction_provider = None;
        }
        schedule
    }

    /// The unified reasoner needs native segments (it cites segment indices).
    pub(crate) fn cg25_reasoner(&self) -> bool {
        self.reasoner && self.native_segments
    }

    /// Rollback to reasoner contract v1 (`cg25.reasoner.1`).
    pub(crate) fn reasoner_v1(&self) -> bool {
        self.reasoner_contract == Some(1)
    }

    pub(crate) fn limiter(&self) -> crate::graph_v2_concurrency::ProviderLimiter {
        if self.concurrency || self.pipelined {
            crate::graph_v2_concurrency::ProviderLimiter::phase0()
        } else {
            crate::graph_v2_concurrency::ProviderLimiter::serial()
        }
    }
    /// The S1 routing version for an app run. Selective routing applies only to
    /// the Muse composition, and never to a production receipt policy.
    pub(crate) fn routing(&self, muse: bool) -> &'static str {
        match (muse, self.selective_negative_diagnostic) {
            (true, true) => classification::MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC,
            (true, false) => classification::MUSE_DIAGNOSTIC_ROUTING,
            (false, _) => APP_DIAGNOSTIC_ROUTING,
        }
    }
    pub(crate) fn audit_ppm(&self, muse: bool) -> BTreeMap<String, u32> {
        if self.routing(muse) == classification::MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC {
            classification::SELECTIVE_NEGATIVE_AUDIT_PPM
                .iter()
                .map(|(stratum, ppm)| ((*stratum).to_owned(), *ppm))
                .collect()
        } else {
            BTreeMap::from([("routine".into(), 50_000)])
        }
    }
}
fn execution(root: &Path, project: &str) -> AppResult<ProjectExecution> {
    let path = root.join("graph-diagnostic-config.json");
    let config: DiagnosticConfig = match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| "graph_diagnostic_config_invalid")?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DiagnosticConfig {
            version: 1,
            ..Default::default()
        },
        Err(_) => return Err(STORAGE),
    };
    if config.version != 1 {
        return Err("graph_diagnostic_config_invalid");
    }
    let selected = config
        .projects
        .get(project)
        .cloned()
        .unwrap_or(ProjectExecution {
            language_provider: GRAPH_LANGUAGE_PROVIDER.into(),
            unlimited: false,
            cg25: None,
        });
    if !matches!(selected.language_provider.as_str(), "openai" | "opencode") {
        return Err("graph_diagnostic_config_invalid");
    }
    Ok(selected)
}

/// Append-only application diagnostic reservations. The Phase 2A ledger belongs
/// to its own harness. Each finished step may append one settlement.
fn ledger(root: &Path) -> AppResult<Connection> {
    let db = Connection::open(root.join("graph-diagnostic-spend.sqlite")).map_err(|_| STORAGE)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS holds (
        id TEXT PRIMARY KEY, reserved INTEGER NOT NULL CHECK(reserved >= 0)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS step_settlements (
        id TEXT PRIMARY KEY REFERENCES holds(id),
        reported INTEGER NOT NULL CHECK(reported >= 0),
        unresolved INTEGER NOT NULL CHECK(unresolved >= 0)
    ) STRICT;",
    )
    .map_err(|_| STORAGE)?;
    Ok(db)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Spend {
    reported_at_configured_rates_microusd: u64,
    unresolved_usage_microusd: u64,
    outstanding_reservations_microusd: u64,
    prior_unsettled_envelopes_microusd: u64,
    provider_invoice_microusd: Option<u64>,
}

impl Spend {
    fn committed(&self) -> u64 {
        self.reported_at_configured_rates_microusd
            + self.unresolved_usage_microusd
            + self.outstanding_reservations_microusd
            + self.prior_unsettled_envelopes_microusd
    }
}

fn spend(db: &Connection) -> AppResult<Spend> {
    db.query_row(
        "SELECT coalesce(sum(s.reported),0), coalesce(sum(s.unresolved),0),
                coalesce(sum(CASE WHEN s.id IS NULL AND h.id GLOB 'step:*' THEN h.reserved ELSE 0 END),0),
                coalesce(sum(CASE WHEN s.id IS NULL AND h.id NOT GLOB 'step:*' THEN h.reserved ELSE 0 END),0)
         FROM holds h LEFT JOIN step_settlements s ON h.id=s.id",
        [],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        },
    )
    .map_err(|_| STORAGE)
    .and_then(|(reported, unresolved, outstanding, prior)| {
        Ok(Spend {
            reported_at_configured_rates_microusd: u64::try_from(reported).map_err(|_| STORAGE)?,
            unresolved_usage_microusd: u64::try_from(unresolved).map_err(|_| STORAGE)?,
            outstanding_reservations_microusd: u64::try_from(outstanding).map_err(|_| STORAGE)?,
            prior_unsettled_envelopes_microusd: u64::try_from(prior).map_err(|_| STORAGE)?,
            provider_invoice_microusd: None,
        })
    })
}

fn settle(root: &Path, id: &str, (reported, unresolved): (u64, u64)) -> AppResult<()> {
    if reported.saturating_add(unresolved) > STEP_HOLD {
        freeze(root)?;
        return Err(OVERSPEND);
    }
    let changed = ledger(root)?
        .execute(
            "INSERT INTO step_settlements SELECT id,?2,?3 FROM holds WHERE id=?1 AND id GLOB 'step:*' AND reserved=?4",
            params![id, reported as i64, unresolved as i64, STEP_HOLD as i64],
        )
        .map_err(|_| STORAGE)?;
    if changed == 1 {
        Ok(())
    } else {
        Err(STORAGE)
    }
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

#[cfg(test)]
fn reserve(root: &Path, id: &str, amount: u64, authorized_ceiling: u64) -> AppResult<()> {
    reserve_scoped(root, id, amount, Some(authorized_ceiling.min(MAX_TOTAL)))
}
fn reserve_scoped(root: &Path, id: &str, amount: u64, ceiling: Option<u64>) -> AppResult<()> {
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
    if ceiling.is_some_and(|limit| {
        spend(&tx).map_or(true, |s| s.committed().saturating_add(amount) > limit)
    }) {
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
    ceiling: Option<u64>,
}
impl ClaimExtractor for HeldExtraction<'_> {
    fn version(&self) -> &str {
        self.inner.version()
    }
    fn accepts_complete_projection(&self, version: &str) -> bool {
        self.inner.accepts_complete_projection(version)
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
            if self.version() == MUSE_EXTRACTOR {
                let old_id = classification::fingerprint(&("p1", CAPPED_MUSE_EXTRACTOR, key));
                let was_reserved: bool = ledger(self.store.data_root())
                    .and_then(|db| {
                        db.query_row(
                            "SELECT EXISTS(SELECT 1 FROM holds WHERE id=?1)",
                            [&old_id],
                            |r| r.get(0),
                        )
                        .map_err(|_| STORAGE)
                    })
                    .map_err(|_| ExtractionFailure::Unavailable)?;
                if was_reserved
                    && !self
                        .store
                        .truncated_muse_sources(&key.project.0)
                        .map_err(|_| ExtractionFailure::Unavailable)?
                        .contains(&key.object.0)
                {
                    return Err(ExtractionFailure::AttemptAlreadyRecorded);
                }
            }
            if self.version() == crate::providers::graph_app::LUNA_EXTRACTOR {
                let old_id = classification::fingerprint(&(
                    "p1",
                    crate::providers::graph_app::LEGACY_LUNA_EXTRACTOR,
                    key,
                ));
                let was_reserved: bool = ledger(self.store.data_root())
                    .and_then(|db| {
                        db.query_row(
                            "SELECT EXISTS(SELECT 1 FROM holds WHERE id=?1)",
                            [&old_id],
                            |r| r.get(0),
                        )
                        .map_err(|_| STORAGE)
                    })
                    .map_err(|_| ExtractionFailure::Unavailable)?;
                if was_reserved
                    && !self
                        .store
                        .luna_citation_recovery_sources(&key.project.0)
                        .map_err(|_| ExtractionFailure::Unavailable)?
                        .contains(&key.object.0)
                {
                    return Err(ExtractionFailure::AttemptAlreadyRecorded);
                }
            }
            let id = classification::fingerprint(&("p1", self.version(), key));
            // The step already holds the monetary cap. This marker prevents resending an
            // interrupted extraction on the same immutable source revision.
            reserve_scoped(self.store.data_root(), &id, 0, self.ceiling).map_err(
                |code| match code {
                    "graph_attempt_already_reserved" => ExtractionFailure::AttemptAlreadyRecorded,
                    BUDGET => ExtractionFailure::Provider(classification::Failure::Budget),
                    OVERSPEND => ExtractionFailure::Provider(classification::Failure::CostOverrun),
                    _ => ExtractionFailure::Unavailable,
                },
            )?;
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

/// Best-effort timing log for providers that are not in the protected Muse
/// audit (Drex, embeddings) and for pipeline steps. Never holds credentials or
/// source text; a write failure never affects a request.
#[derive(Clone)]
pub(crate) struct Timing(Option<std::path::PathBuf>);
impl Timing {
    pub(crate) fn for_project(root: &Path, project: &str) -> Self {
        let valid = project
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        Self(valid.then(|| root.join(format!("graph-timing-{project}.jsonl"))))
    }
    pub(crate) fn log(&self, event: serde_json::Value) {
        use std::io::Write;
        let Some(path) = &self.0 else { return };
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut record = event;
        record["at"] = serde_json::json!(time::OffsetDateTime::now_utc().to_string());
        if let Ok(mut bytes) = serde_json::to_vec(&record) {
            bytes.push(b'\n');
            let _ = options.open(path).and_then(|mut f| f.write_all(&bytes));
        }
    }
}

struct MeteredDrex<'a>(
    &'a dyn Provider,
    &'a StepUsage,
    &'a std::sync::OnceLock<classification::Failure>,
    &'a Timing,
);
impl Provider for MeteredDrex<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.0.descriptor()
    }
    fn classify<'a>(
        &'a self,
        request: &'a Request,
    ) -> BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            if let Some(&reason) = self.2.get() {
                return Err(ProviderFailure {
                    reason,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            let rate = self.descriptor().input_microusd_per_million;
            let bound =
                app_usage::cost(crate::providers::graph_drex::INPUT_TOKEN_LIMIT, 0, rate, 0);
            let dispatch = self.1.dispatch(bound).ok_or(ProviderFailure {
                reason: classification::Failure::Budget,
                input_tokens: None,
                output_tokens: None,
            })?;
            // O1: "queued" is the intent before pacing; the adapter logs
            // "dispatch" at the actual network send.
            self.3.log(serde_json::json!({"provider":"drex","request_id":request.id,"state":"queued","pairs":request.inputs.len()}));
            let result = self.0.classify(request).await;
            self.3.log(
                serde_json::json!({"provider":"drex","request_id":request.id,
                "state": if result.is_ok() {"response"} else {"failure"},
                "failure": result.as_ref().err().map(|e| format!("{:?}", e.reason)),
                "input_tokens": result.as_ref().ok().and_then(|r| r.input_tokens)}),
            );
            if result
                .as_ref()
                .err()
                .is_some_and(|error| error.reason == classification::Failure::NotConfigured)
            {
                let _ = self.2.set(classification::Failure::NotConfigured);
            }
            if let Ok(reply) = &result {
                if let Some(tokens) = reply
                    .input_tokens
                    .filter(|n| *n <= crate::providers::graph_drex::INPUT_TOKEN_LIMIT)
                {
                    dispatch.report(app_usage::cost(tokens, 0, rate, 0));
                }
            }
            result
        })
    }
}

struct MeteredEmbedding<'a>(
    &'a dyn embedding::Provider,
    &'a StepUsage,
    &'a std::sync::OnceLock<classification::Failure>,
    &'a Timing,
);
impl embedding::Provider for MeteredEmbedding<'_> {
    fn identity(&self) -> &crate::graph_v2::project::EmbeddingIdentity {
        self.0.identity()
    }
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> BoxFuture<'a, Result<embedding::Batch, embedding::Failure>> {
        Box::pin(async move {
            if self.2.get().is_some() {
                return Err(embedding::Failure::Credential);
            }
            let bound = texts.iter().map(|text| text.len() as u64).sum();
            let dispatch = self
                .1
                .dispatch(app_usage::cost(bound, 0, EMBEDDING_RATE, 0))
                .ok_or(embedding::Failure::Budget)?;
            let id = uuid::Uuid::new_v4().to_string();
            self.3.log(serde_json::json!({"provider":"openai","request_id":id,"state":"dispatch","texts":texts.len()}));
            let result = self.0.embed(texts).await;
            self.3
                .log(serde_json::json!({"provider":"openai","request_id":id,
                "state": if result.is_ok() {"response"} else {"failure"},
                "input_tokens": result.as_ref().ok().and_then(|r| r.input_tokens)}));
            if matches!(&result, Err(embedding::Failure::Credential)) {
                let _ = self.2.set(classification::Failure::NotConfigured);
            }
            if let Ok(reply) = &result {
                if let Some(tokens) = reply.input_tokens {
                    dispatch.report(app_usage::cost(tokens, 0, EMBEDDING_RATE, 0));
                }
            }
            result
        })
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
    language_provider: String,
    budget_unlimited: bool,
    language_provider_configured: bool,
    provider_changed: bool,
    drex_configured: bool,
    embedding_ready: bool,
    max_batch_microusd: u64,
    reservation_step_microusd: u64,
    remaining_microusd: u64,
    spend: Spend,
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

/// CGv2.5 tiered graph: Related (object vectors, no AI), Possible, Agreed
/// and Confirmed typed relations with evidence and disagreements.
#[tauri::command]
pub fn cg25_graph(
    store: State<'_, RuntimeHandle>,
    project_id: String,
) -> AppResult<crate::storage::graph_v25_reasoner::View> {
    store.cg25_view(&project_id).map_err(|_| STORAGE)
}

/// CGv2.5: Confirmed is explicit user acceptance; rejection hides the relation.
#[tauri::command]
pub fn cg25_decide(
    store: State<'_, RuntimeHandle>,
    project_id: String,
    relation_id: String,
    accept: bool,
) -> AppResult<String> {
    store
        .decide_cg25_relation(&project_id, &relation_id, accept)
        .map_err(|_| "graph_relation_stale")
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

fn restored_phase(progress: &Progress) -> &'static str {
    if progress.jobs.get("running").copied().unwrap_or(0) > 0 {
        "interrupted"
    } else if progress.dirty_sources > 0 || progress.incomplete_sources > 0 {
        "paused"
    } else {
        "completed"
    }
}

#[tauri::command]
pub fn cg2_processing(
    store: State<'_, RuntimeHandle>,
    jobs: State<'_, Controller>,
    ai: State<'_, Arc<AiService>>,
    project_id: String,
) -> AppResult<Processing> {
    let execution = execution(store.data_root(), &project_id)?;
    let enrolled = store.app_graph_enrolled(&project_id)?;
    let embedding_ready = store
        .graph_embedding(&project_id)
        .map_err(|_| STORAGE)?
        .is_some_and(|cfg| {
            cfg.cloud_consent
                && cfg.availability == crate::graph_v2::project::Availability::Available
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
    let spend = spend(&ledger(store.data_root())?)?;
    let progress = enrolled
        .then(|| store.evolution_progress(&project_id))
        .transpose()
        .map_err(|_| STORAGE)?;
    let phase = phase.or_else(|| progress.as_ref().map(restored_phase));
    Ok(Processing {
        enrolled,
        running,
        phase,
        error: error.or_else(|| halted.then_some(OVERSPEND)),
        embedding_ready,
        openai_configured: ai.has_credential("openai").unwrap_or(false),
        language_provider_configured: ai
            .has_credential(&execution.language_provider)
            .unwrap_or(false),
        provider_changed: store
            .app_graph_provider_changed(&project_id, &execution.language_provider)?,
        language_provider: execution.language_provider,
        budget_unlimited: execution.unlimited,
        drex_configured: ai.drex_credential().api_key().is_some(),
        max_batch_microusd: STEP_HOLD * u64::from(STEPS_PER_BATCH),
        reservation_step_microusd: STEP_HOLD,
        remaining_microusd: if halted || execution.unlimited {
            0
        } else {
            MAX_TOTAL.saturating_sub(spend.committed())
        },
        spend,
        progress,
    })
}

#[tauri::command]
pub fn cg2_configure_drex(ai: State<'_, Arc<AiService>>, secret: Option<String>) -> AppResult<()> {
    ai.configure_drex(secret.as_deref())
        .map_err(|_| "graph_credential_not_saved")
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn cg2_start(
    store: State<'_, RuntimeHandle>,
    jobs: State<'_, Controller>,
    ai: State<'_, Arc<AiService>>,
    project_id: String,
    consent: bool,
    authorized_microusd: u64,
    language_provider: Option<String>,
    retry_object: Option<String>,
) -> AppResult<()> {
    if !consent {
        return Err("graph_consent_required");
    }
    store.app_graph_access(&project_id)?;
    let execution = execution(store.data_root(), &project_id)?;
    let configured_provider = execution.language_provider.as_str();
    if language_provider.as_deref().unwrap_or("openai") != configured_provider {
        return Err("graph_provider_changed");
    }
    let language_provider = configured_provider;
    if !ai.has_credential("openai").unwrap_or(false)
        || !ai.has_credential(language_provider).unwrap_or(false)
        || ai.drex_credential().api_key().is_none()
    {
        return Err("graph_credentials_required");
    }
    let config = store
        .graph_embedding(&project_id)
        .map_err(|_| STORAGE)?
        .filter(|cfg| {
            cfg.cloud_consent
                && cfg.availability == crate::graph_v2::project::Availability::Available
        })
        .ok_or("graph_embedding_consent_required")?;
    let embedding = OpenAiGraph::for_project(&ai, &config.identity)
        .map_err(|_| "graph_embedding_unavailable")?;
    let usage = Arc::new(StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS));
    let mut providers = Providers::new(&ai, &usage, language_provider)
        .map_err(|_| "graph_providers_unavailable")?
        .with_audit(store.data_root(), &project_id)?;
    // CGv2.5: Drex batch size selected by the batch qualification.
    if let Some(batch) = execution.cg25.and_then(|f| f.drex_batch) {
        let batch = batch.clamp(1, Phase0Flags::MAX_DREX_BATCH);
        // Batches above 3 use the 64 KiB body envelope validated by the probe.
        providers.one = providers
            .one
            .with_batch_limits(batch, if batch > 3 { 65_536 } else { 24_576 });
    }
    let mut active = jobs.0.lock().map_err(|_| STORAGE)?;
    if active.values().any(|job| job.running) {
        return Err("graph_analysis_already_running");
    }
    if frozen(store.data_root())? || store.app_graph_has_overrun()? {
        return Err(OVERSPEND);
    }
    let committed = spend(&ledger(store.data_root())?)?.committed();
    let ceiling = if execution.unlimited {
        None
    } else {
        Some(committed.saturating_add(authorized_microusd).min(MAX_TOTAL))
    };
    if ceiling.is_some_and(|limit| committed.saturating_add(STEP_HOLD) > limit) {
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
    // Scoped (CGv2.5) projects never run the project-wide frontier wave at
    // start; only a pending bounded reconciliation is honoured.
    let scoped_project = execution.cg25.is_some_and(|f| f.scoped_discovery);
    if scoped_project {
        store
            .refresh_scoped_reconciliation(&project_id)
            .map_err(|_| STORAGE)?;
    } else {
        store
            .refresh_discovery_deltas(&project_id)
            .map_err(|_| STORAGE)?;
    }
    store
        .resume_cancelled_evolution(&project_id)
        .map_err(|_| STORAGE)?;
    store
        .resume_luna_citations(&project_id)
        .map_err(|_| STORAGE)?;
    store
        .resume_p4_wire_failures(&project_id)
        .map_err(|_| STORAGE)?;
    // CGv2.5: a reasoner request in flight when the process ended may have
    // reached the provider; it becomes uncertain and is never resent.
    store
        .recover_reasoner_requests(&project_id)
        .map_err(|_| STORAGE)?;
    store
        .stale_cg25_relations(&project_id)
        .map_err(|_| STORAGE)?;
    if store.app_graph_next_work(&project_id)?.is_none()
        && !store.app_graph_provider_changed(&project_id, language_provider)?
    {
        return Err("graph_no_eligible_work");
    }
    store.grant_app_graph(&project_id, language_provider, true)?;
    let stop = Arc::new(AtomicBool::new(false));
    providers.one.cancel_on(stop.clone());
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

    let muse = language_provider == "opencode";
    let flags = execution.cg25.unwrap_or_default();
    let mut schedule = flags.schedule(muse);
    if flags.cg25_reasoner() {
        schedule.reasoner = Some(if flags.reasoner_v1() {
            providers.reasoner.clone()
        } else {
            providers.reasoner_v2.clone()
        });
        if let Some(batch) = flags.reasoner_batch {
            schedule.reasoner_batch = batch.clamp(1, crate::graph_v2::reasoner::MAX_PARTNERS);
        }
    }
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
            ceiling,
        };
        let policy = Policy {
            version: flags.routing(muse).into(),
            seed: 2041,
            audit_ppm: flags.audit_ppm(muse),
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
        let timing = Timing::for_project(store.data_root(), &project_id);
        {
            let sends = timing.clone();
            providers.one.observe_sends(Arc::new(move |id: &str| {
                sends
                    .log(serde_json::json!({"provider":"drex","request_id":id,"state":"dispatch"}));
            }));
        }
        let drex = MeteredDrex(&providers.one, &usage, &providers.throttle, &timing);
        let embedding = MeteredEmbedding(&embedding, &usage, &providers.throttle, &timing);
        let segments = crate::graph_v2::segments::SegmentExtractor;
        let pipeline = Pipeline {
            notices: None,
            extractor: if flags.native_segments {
                Some(&segments as &dyn crate::graph_v2::claims::ClaimExtractor)
            } else {
                Some(&extractor)
            },
            one: &drex,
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
                rate: Some(EMBEDDING_RATE),
            }),
        };
        let throttle_code = |reason: &classification::Failure| -> &'static str {
            match reason {
                classification::Failure::NotConfigured => "graph_credentials_rejected",
                classification::Failure::ProviderQuota if muse => "graph_opencode_quota",
                classification::Failure::ProviderRateLimit if muse => "graph_opencode_rate_limit",
                classification::Failure::InvalidSchema if muse => "graph_opencode_request_rejected",
                classification::Failure::ProviderQuota => "graph_openai_quota",
                classification::Failure::ProviderRateLimit => "graph_openai_rate_limit",
                _ if muse => "graph_opencode_throttled",
                _ => "graph_openai_throttled",
            }
        };
        let mut outcome = "paused";
        let mut error = None;
        let mut steps_remaining = STEPS_PER_BATCH;
        if schedule.pipelining() {
            // CGv2.5 Phase 0b: several source jobs at once, one durable hold and
            // one usage meter per step, one shared provider limiter.
            let report = crate::graph_v2_pipeline::drive(
                &store,
                &project_id,
                &pipeline,
                &schedule,
                &stop,
                &crate::graph_v2_pipeline::wall_clock,
                || store.app_graph_next_work(&project_id),
                || {
                    let id = format!("step:{}", uuid::Uuid::new_v4());
                    reserve_scoped(store.data_root(), &id, STEP_HOLD, ceiling).map_err(|code| {
                        (if code == BUDGET { "budget_exhausted" } else { "failed" }, Some(code))
                    })?;
                    timing.log(serde_json::json!({"provider":"worker","request_id":id,"state":"step_begin"}));
                    Ok(crate::graph_v2_pipeline::Ticket {
                        id,
                        meter: Arc::new(StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS)),
                    })
                },
                |ticket, result| {
                    use crate::graph_v2_pipeline::Control;
                    timing.log(serde_json::json!({"provider":"worker","request_id":ticket.id,"state":"step_end",
                        "result": match result { Ok(Some(state)) => format!("{state:?}"), Ok(None) => "no_lease".into(), Err(_) => "error".into() }}));
                    // As in the serial worker: a failed or overrun step keeps its
                    // whole durable hold; a successful one releases what it did not use.
                    if result.is_ok()
                        && !providers.overrun.load(Ordering::Acquire)
                        && store.app_graph_has_overrun() == Ok(false)
                    {
                        if let Err(code) = settle(store.data_root(), &ticket.id, ticket.meter.take()) {
                            return Control::Drain { outcome: "failed", error: Some(code) };
                        }
                    }
                    if let Some(reason) = providers.throttle.get() {
                        return Control::Drain { outcome: "provider_throttled", error: Some(throttle_code(reason)) };
                    }
                    if result.is_err() {
                        return Control::Drain { outcome: "failed", error: Some(STORAGE) };
                    }
                    match store.app_graph_has_overrun() {
                        _ if providers.overrun.load(Ordering::Acquire) => Control::Drain {
                            outcome: "failed",
                            error: Some(freeze(store.data_root()).err().unwrap_or(OVERSPEND)),
                        },
                        Ok(true) => Control::Drain {
                            outcome: "failed",
                            error: Some(freeze(store.data_root()).err().unwrap_or(OVERSPEND)),
                        },
                        Ok(false) => Control::Continue,
                        Err(_) => Control::Drain { outcome: "failed", error: Some(STORAGE) },
                    }
                },
            )
            .await;
            outcome = report.outcome;
            error = report.error;
        } else {
            loop {
                if stop.load(Ordering::Acquire) {
                    outcome = "cancelled";
                    break;
                }
                let now = time::OffsetDateTime::now_utc().unix_timestamp();
                match store.app_graph_next_work(&project_id) {
                    Ok(None) => break,
                    Ok(Some(due)) if due > now => {
                        stage("waiting_to_retry");
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        continue;
                    }
                    Ok(Some(_)) => {}
                    Err(code) => {
                        outcome = "failed";
                        error = Some(code);
                        break;
                    }
                }
                if steps_remaining == 0 {
                    tokio::task::yield_now().await;
                    steps_remaining = STEPS_PER_BATCH;
                    continue;
                }
                steps_remaining -= 1;
                let step = format!("step:{}", uuid::Uuid::new_v4());
                if let Err(code) = reserve_scoped(store.data_root(), &step, STEP_HOLD, ceiling) {
                    outcome = if code == BUDGET {
                        "budget_exhausted"
                    } else {
                        "failed"
                    };
                    error = Some(code);
                    break;
                }
                let result = store
                    .step_evolution_with(
                        &project_id,
                        time::OffsetDateTime::now_utc().unix_timestamp(),
                        &pipeline,
                        &stop,
                        &schedule,
                    )
                    .await;
                // A crash before settlement keeps the entire durable hold. A
                // successful step can release only the allowance it did not use.
                if result.is_ok()
                    && !providers.overrun.load(Ordering::Acquire)
                    && store.app_graph_has_overrun() == Ok(false)
                {
                    if let Err(code) = settle(store.data_root(), &step, usage.take()) {
                        outcome = "failed";
                        error = Some(code);
                        break;
                    }
                }
                if let Some(reason) = providers.throttle.get() {
                    outcome = "provider_throttled";
                    error = Some(throttle_code(reason));
                    break;
                }
                match result {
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
    fn cg25_flags_activate_the_full_phase1_pipeline() {
        let flags: Phase0Flags = serde_json::from_str(
            r#"{"pipelined":true,"pipelined_jobs":8,"streaming":true,"scoped_discovery":true,
                "native_segments":true,"reasoner":true,"selective_negative_diagnostic":true}"#,
        )
        .unwrap();
        let schedule = flags.schedule(true);
        assert_eq!(schedule.max_running, 8);
        assert!(schedule.scoped_discovery && schedule.streaming);
        assert_eq!(
            schedule.extraction_provider, None,
            "P1 takes no provider slot"
        );
        assert!(flags.cg25_reasoner());
        assert!(!flags.reasoner_v1(), "contract v2 is the default");
        let rollback: Phase0Flags = serde_json::from_str(
            r#"{"reasoner":true,"native_segments":true,"reasoner_contract":1}"#,
        )
        .unwrap();
        assert!(rollback.reasoner_v1());
        assert_eq!(
            flags.routing(true),
            classification::MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC
        );
        // The reasoner never runs without native segments; defaults stay legacy.
        let partial: Phase0Flags = serde_json::from_str(r#"{"reasoner":true}"#).unwrap();
        assert!(!partial.cg25_reasoner());
        let legacy = Phase0Flags::default();
        assert!(!legacy.cg25_reasoner() && !legacy.schedule(true).scoped_discovery);
        assert!(legacy.schedule(true).reasoner.is_none());
    }

    #[test]
    fn phase0_flags_are_off_by_default_scoped_per_project_and_selective_only_for_muse() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("graph-diagnostic-config.json"),
            br#"{"version":1,"projects":{
                "legacy":{"language_provider":"opencode","unlimited":true},
                "phase0":{"language_provider":"opencode","unlimited":false,
                          "cg25":{"concurrency":true,"selective_negative_diagnostic":true}},
                "luna":{"language_provider":"openai","unlimited":false,
                        "cg25":{"selective_negative_diagnostic":true}}}}"#,
        )
        .unwrap();
        let legacy = execution(root.path(), "legacy")
            .unwrap()
            .cg25
            .unwrap_or_default();
        assert_eq!(legacy, Phase0Flags::default());
        assert_eq!(legacy.limiter().limit("opencode"), 1);
        assert_eq!(
            legacy.routing(true),
            classification::MUSE_DIAGNOSTIC_ROUTING
        );
        let phase0 = execution(root.path(), "phase0").unwrap().cg25.unwrap();
        assert_eq!(phase0.limiter().limit("opencode"), 8);
        assert_eq!(
            phase0.routing(true),
            classification::MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC
        );
        assert_eq!(
            phase0.audit_ppm(true).len(),
            classification::SELECTIVE_NEGATIVE_AUDIT_PPM.len()
        );
        let luna = execution(root.path(), "luna").unwrap().cg25.unwrap();
        assert_eq!(
            luna.routing(false),
            APP_DIAGNOSTIC_ROUTING,
            "selective routing is Muse-only"
        );
        assert_eq!(
            luna.limiter().limit("openai"),
            1,
            "concurrency stays off unless enabled"
        );
        std::fs::write(root.path().join("graph-diagnostic-config.json"),
            br#"{"version":1,"projects":{"x":{"language_provider":"opencode","unlimited":false,"cg25":{"bypass":true}}}}"#).unwrap();
        assert_eq!(
            execution(root.path(), "x").err(),
            Some("graph_diagnostic_config_invalid")
        );
    }

    #[test]
    fn owner_project_configuration_is_scoped_and_unlimited_ledger_keeps_reservations() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            execution(root.path(), "old").unwrap().language_provider,
            "openai"
        );
        std::fs::write(root.path().join("graph-diagnostic-config.json"),
            br#"{"version":1,"projects":{"muse":{"language_provider":"opencode","unlimited":true}}}"#).unwrap();
        let selected = execution(root.path(), "muse").unwrap();
        assert_eq!(selected.language_provider, "opencode");
        assert!(selected.unlimited);
        assert!(!execution(root.path(), "old").unwrap().unlimited);
        reserve(root.path(), "historical", MAX_TOTAL, MAX_TOTAL).unwrap();
        assert_eq!(
            reserve(root.path(), "step:bounded", STEP_HOLD, MAX_TOTAL),
            Err(BUDGET)
        );
        reserve_scoped(root.path(), "step:owner-unlimited", STEP_HOLD, None).unwrap();
        assert_eq!(
            reserve_scoped(root.path(), "step:owner-unlimited", STEP_HOLD, None),
            Err("graph_attempt_already_reserved")
        );
        settle(root.path(), "step:owner-unlimited", (100, 200)).unwrap();
        let current = spend(&ledger(root.path()).unwrap()).unwrap();
        assert_eq!(current.committed(), MAX_TOTAL + 300);
        assert_eq!(current.unresolved_usage_microusd, 200);
        assert_eq!(current.prior_unsettled_envelopes_microusd, MAX_TOTAL);
    }

    #[test]
    fn muse_configuration_uses_exact_model_contracts_and_independent_verifier() {
        use crate::graph_v2::verification::Verifier;
        use crate::providers::{ai_config::AiConfigStore, secrets::tests::MemorySecretStore};
        let root = tempfile::tempdir().unwrap();
        let ai = AiService::new(
            AiConfigStore::new(root.path().join("ai.json")),
            Arc::new(MemorySecretStore::default()),
            None,
        );
        let usage = Arc::new(StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS));
        let providers = Providers::new(&ai, &usage, "opencode").unwrap();
        assert_eq!(providers.extractor.version(), MUSE_EXTRACTOR);
        for d in [providers.two.descriptor(), providers.verifier.descriptor()] {
            assert_eq!(d.provider, "opencode");
            assert_eq!(d.model, "muse-spark-1.3-contributor");
            assert!(d.valid());
            assert_eq!(d.output_microusd_per_million, 200_000);
        }
        assert_ne!(
            providers.two.descriptor().key(),
            providers.verifier.descriptor().key()
        );
        assert!(providers
            .verifier
            .qualified_for(crate::graph_v2::verification::MUSE_DIAGNOSTIC_POLICY));
        assert!(!providers
            .verifier
            .qualified_for(crate::graph_v2::verification::POLICY));
    }

    #[test]
    fn graph_composition_stays_on_luna_when_general_text_provider_changes() {
        use crate::graph_v2::verification::Verifier;
        use crate::providers::{ai_config::AiConfigStore, secrets::tests::MemorySecretStore};
        let root = tempfile::tempdir().unwrap();
        let ai = AiService::new(
            AiConfigStore::new(root.path().join("ai.json")),
            Arc::new(MemorySecretStore::default()),
            None,
        );
        ai.set_credential("opencode", "fixture-go-key").unwrap();
        assert_eq!(ai.language_provider(), "opencode");
        let usage = Arc::new(StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS));
        let providers = Providers::new(&ai, &usage, GRAPH_LANGUAGE_PROVIDER).unwrap();
        assert_eq!(
            providers.extractor.version(),
            crate::providers::graph_app::LUNA_EXTRACTOR
        );
        for descriptor in [providers.two.descriptor(), providers.verifier.descriptor()] {
            assert_eq!(descriptor.provider, "openai");
            assert_eq!(descriptor.model, "gpt-6-luna");
        }
        assert_eq!(
            providers.one.descriptor(),
            &crate::providers::graph_drex::descriptor()
        );
    }

    #[test]
    fn rejected_embedding_credentials_halt_without_releasing_unknown_usage() {
        struct Rejected(crate::graph_v2::project::EmbeddingIdentity);
        impl embedding::Provider for Rejected {
            fn identity(&self) -> &crate::graph_v2::project::EmbeddingIdentity {
                &self.0
            }
            fn embed<'a>(
                &'a self,
                _: &'a [String],
            ) -> BoxFuture<'a, Result<embedding::Batch, embedding::Failure>> {
                Box::pin(async { Err(embedding::Failure::Credential) })
            }
        }
        let provider = Rejected(
            crate::providers::graph_embedding::OPTIONS[2].identity("2026-11-22T00:00:00Z".into()),
        );
        let usage = StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS);
        let halt = std::sync::OnceLock::new();
        let metered = MeteredEmbedding(&provider, &usage, &halt, &Timing(None));
        use crate::graph_v2::embedding::Provider;
        assert!(matches!(
            crate::recall::testing::run(metered.embed(&["fixture".into()])),
            Err(embedding::Failure::Credential)
        ));
        assert_eq!(halt.get(), Some(&classification::Failure::NotConfigured));
        assert!(usage.take().1 > 0);
    }

    #[test]
    fn luna_wire_upgrade_does_not_dispatch_over_an_unknown_legacy_hold() {
        use crate::providers::graph_app::{LEGACY_LUNA_EXTRACTOR, LUNA_EXTRACTOR};
        use crate::{
            runtime::NativeRuntime,
            storage::{capture_store::CreateCaptureInput, knowledge_store::NewKnowledgeObject},
        };
        use std::sync::atomic::AtomicUsize;
        struct NeverDispatch(AtomicUsize);
        impl ClaimExtractor for NeverDispatch {
            fn version(&self) -> &str {
                LUNA_EXTRACTOR
            }
            fn extract<'a>(
                &'a self,
                _: &'a Snapshot,
            ) -> BoxFuture<'a, Result<Extraction, ExtractionFailure>> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Err(ExtractionFailure::Unavailable) })
            }
        }
        let root = tempfile::tempdir().unwrap();
        let store = NativeRuntime::acquire(root.path()).unwrap();
        let project = store
            .create_graph_project(
                "Unknown hold",
                &crate::providers::graph_embedding::OPTIONS[2]
                    .identity("2026-11-22T00:00:00Z".into()),
                true,
            )
            .unwrap()
            .id;
        let capture = store
            .create(CreateCaptureInput {
                source: "text".into(),
                content: "A. Source.".into(),
                project_id: Some(project.clone()),
            })
            .unwrap();
        let object = store
            .record_distillation(
                &capture.id,
                vec![NewKnowledgeObject {
                    kind: "idea".into(),
                    title: "A".into(),
                    body: "Source.".into(),
                    source_start: 0,
                    source_end: 10,
                }],
            )
            .unwrap()
            .remove(0);
        let source = store.graph_claim_source(&project, &object.id).unwrap();
        let snapshot = source.snapshot();
        let old = classification::fingerprint(&("p1", LEGACY_LUNA_EXTRACTOR, &snapshot.key));
        reserve(root.path(), &old, 0, MAX_TOTAL).unwrap();
        let inner = NeverDispatch(AtomicUsize::new(0));
        let stop = AtomicBool::new(false);
        let held = HeldExtraction {
            inner: &inner,
            store: &store,
            stop: &stop,
            ceiling: Some(MAX_TOTAL),
        };
        assert!(matches!(
            crate::recall::testing::run(held.extract(snapshot)),
            Err(ExtractionFailure::AttemptAlreadyRecorded)
        ));
        assert_eq!(inner.0.load(Ordering::SeqCst), 0);
        let new = classification::fingerprint(&("p1", LUNA_EXTRACTOR, &snapshot.key));
        assert!(!ledger(root.path())
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM holds WHERE id=?1)",
                [&new],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
    }

    #[test]
    fn processing_phase_is_reconstructed_from_reopened_storage() {
        use crate::{recall::testing::Lab, storage::capture_store::CaptureStore};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("arthur.db");
        let store = CaptureStore::open(&path).unwrap();
        let project = store.create_project("Restart status").unwrap().id;
        store.enroll_evolution(&project).unwrap();
        drop(store);
        let lab = Lab {
            store: CaptureStore::open(&path).unwrap(),
        };
        assert_eq!(
            restored_phase(&lab.store.evolution_progress(&project).unwrap()),
            "completed"
        );
        lab.object(
            &project,
            "idea",
            "Queued source",
            "Waiting for explicit analysis.",
        );
        assert_eq!(
            restored_phase(&lab.store.evolution_progress(&project).unwrap()),
            "paused"
        );
    }

    #[test]
    fn graph_application_spend_reservations_survive_reopen_and_refuse_duplicates() {
        let root = tempfile::tempdir().unwrap();
        reserve(root.path(), "step-1", MAX_TOTAL - STEP_HOLD, MAX_TOTAL).unwrap();
        reserve(root.path(), "p1-revision", 0, MAX_TOTAL).unwrap();
        assert_eq!(
            reserve(root.path(), "p1-revision", 0, MAX_TOTAL),
            Err("graph_attempt_already_reserved")
        );
        reserve(root.path(), "step-2", STEP_HOLD, MAX_TOTAL).unwrap();
        assert_eq!(
            spend(&ledger(root.path()).unwrap()).unwrap().committed(),
            MAX_TOTAL
        );
        assert_eq!(
            reserve(root.path(), "step-3", STEP_HOLD, MAX_TOTAL),
            Err(BUDGET)
        );
        freeze(root.path()).unwrap();
        assert_eq!(reserve(root.path(), "step-4", 0, MAX_TOTAL), Err(OVERSPEND));
    }
    #[test]
    fn graph_application_settlement_releases_unused_envelope_but_preserves_unknown_usage() {
        let root = tempfile::tempdir().unwrap();
        reserve(root.path(), "historical", 20_000, MAX_TOTAL).unwrap();
        reserve(root.path(), "step:interrupted", STEP_HOLD, MAX_TOTAL).unwrap();
        reserve(root.path(), "step:finished", STEP_HOLD, MAX_TOTAL).unwrap();
        let metering = StepUsage::new(STEP_HOLD, STEP_PRICED_REQUESTS);
        metering.dispatch(400).unwrap().report(32);
        let _unmetered = metering.dispatch(1200).unwrap();
        assert!(metering.dispatch(STEP_HOLD).is_none());
        settle(root.path(), "step:finished", metering.take()).unwrap();
        let totals = spend(&ledger(root.path()).unwrap()).unwrap();
        assert_eq!(totals.reported_at_configured_rates_microusd, 32);
        assert_eq!(totals.unresolved_usage_microusd, 1200);
        assert_eq!(totals.outstanding_reservations_microusd, STEP_HOLD);
        assert_eq!(totals.prior_unsettled_envelopes_microusd, 20_000);
        assert_eq!(totals.committed(), 141_232);
        assert_eq!(settle(root.path(), "step:finished", (0, 0)), Err(STORAGE));
    }

    #[test]
    fn graph_application_approval_covers_multiple_batches_but_caps_reservations() {
        let root = tempfile::tempdir().unwrap();
        let prior = MAX_TOTAL - 200_000;
        reserve(root.path(), "historical", prior, MAX_TOTAL).unwrap();
        let ceiling = prior + 150_000;
        for n in 0..STEPS_PER_BATCH * 2 {
            let id = format!("step:{n}");
            reserve(root.path(), &id, STEP_HOLD, ceiling).unwrap();
            settle(root.path(), &id, (1_000, 0)).unwrap();
        }
        reserve(root.path(), "step:unknown", STEP_HOLD, ceiling).unwrap();
        assert_eq!(
            reserve(root.path(), "step:next", STEP_HOLD, ceiling),
            Err(BUDGET)
        );
        assert_eq!(
            spend(&ledger(root.path()).unwrap()).unwrap().committed(),
            prior + 16_000 + STEP_HOLD
        );
    }
}
