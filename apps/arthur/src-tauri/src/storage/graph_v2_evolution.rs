//! Explicit project worker over committed source clocks and the P1–P4 pipeline.
use super::{
    capture_store::{CaptureStore, StoreError},
    graph_v2_claims::{current_source, projection_in, ProjectionError},
    graph_v2_classification::{current, decode, encode, Error, Result},
    graph_v2_index::IndexBudget,
    graph_v2_store::has_embedding,
    graph_v2_verification::{load_edge, persist, Edge},
    journal::JournaledError,
};
use crate::graph_v2::{
    claims::{Extraction, ExtractionFailure, ExtractionStatus},
    classification::{
        audit_metrics, fingerprint, Coverage, Failure, Input, Observation, Policy, Provider,
    },
    evolution::{align, Alignment, Change, VERSION},
    project::ExecutionMode,
    retrieval::{self, Candidate, Channel, Endpoint, Pair},
    verification::{Origin, Reason, Status, Verifier},
    ONTOLOGY_VERSION,
};
use crate::graph_v2_concurrency::{ProviderLimiter, Schedule};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_ATTEMPTS: i64 = 3;
/// Queued sources that need indexing and are preferred over discovery at each lease.
const UNINDEXED_PRIORITY: usize = 64;
const MAX_IMPACT: usize = 512;
const MAX_CANDIDATES: usize = 128;
const TRUNCATED_MUSE_SOURCES: &str = "SELECT p.object_id FROM cg2_claim_projections p
    JOIN knowledge_objects o ON o.id=p.object_id AND o.project_id=p.project_id AND o.current_revision_id=p.revision_id
    WHERE p.project_id=?1 AND p.extractor=?2 AND json_extract(p.payload,'$.status')='failed'
    AND EXISTS(SELECT 1 FROM cg2_evolution_jobs j JOIN cg2_evolution_attempts a ON a.job_id=j.id
        WHERE j.project_id=p.project_id AND j.object_id=p.object_id
        AND json_extract(j.snapshot,'$.source.revision')=p.revision_id
        AND EXISTS(SELECT 1 FROM json_each(a.diagnostic,'$.reasons') WHERE value='claim_extraction_provider_Truncated'))";

const FAILED_LUNA_CITATIONS: &str = "SELECT p.object_id FROM cg2_claim_projections p
    JOIN knowledge_objects o ON o.id=p.object_id AND o.project_id=p.project_id AND o.current_revision_id=p.revision_id
    WHERE p.project_id=?1 AND p.extractor=?2 AND json_extract(p.payload,'$.status')='failed'
    AND EXISTS(SELECT 1 FROM cg2_evolution_jobs j JOIN cg2_evolution_attempts a ON a.job_id=j.id
        WHERE j.project_id=p.project_id AND j.object_id=p.object_id
        AND json_extract(j.snapshot,'$.source.revision')=p.revision_id
        AND EXISTS(SELECT 1 FROM json_each(a.diagnostic,'$.reasons') WHERE value='claim_extraction_provider_InvalidCitation'))";

// Release only claim pairs whose prior owner received a definite model mismatch.
const FAILED_PREVIOUS_DREX_PAIRS: &str = "SELECT pair.id, owner.object_id
    FROM cg2_evolution_pairs pair
    JOIN cg2_evolution_jobs owner ON owner.id=pair.job_id
    JOIN knowledge_objects o ON o.id=owner.object_id AND o.project_id=owner.project_id
    JOIN cg2_semantic_runs r ON r.id=pair.run_id AND r.project_id=owner.project_id
    JOIN cg2_semantic_observations obs ON obs.run_id=pair.run_id AND obs.candidate_id=pair.candidate_id
    WHERE owner.project_id=?1 AND owner.state<>'running'
    AND o.current_revision_id=json_extract(owner.snapshot,'$.source.revision')
    AND json_extract(r.manifest,'$.one.model')=?2
    AND json_extract(obs.payload,'$.failure')='model_mismatch'
    AND EXISTS(SELECT 1 FROM cg2_semantic_requests q, json_each(q.candidates) candidate
        WHERE q.run_id=r.id AND candidate.value=pair.candidate_id
        AND q.stage='one' AND q.state='finished' AND json_extract(q.accounting,'$.failure')='model_mismatch')
    AND NOT EXISTS(SELECT 1 FROM cg2_semantic_requests q, json_each(q.candidates) candidate
        WHERE q.run_id=r.id AND candidate.value=pair.candidate_id
        AND q.state IN ('in_flight','uncertain'))";

/// Settled sources that focused a still-current idea pair which a retired
/// reasoner version resolved or whose answers it rejected (a later version may
/// accept them). Each gets one new job; the re-run re-owns the
/// pair under the current version, so it no longer matches afterwards.
fn outdated_reasoner_sources() -> String {
    let retired = crate::providers::graph_app::RETIRED_REASONERS_V2
        .iter()
        .map(|v| format!("'{v}'"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "SELECT s.object_id
    FROM cg2_evolution_sources s
    JOIN cg25_reasoner_requests r ON r.project_id=s.project_id AND r.focus_object=s.object_id
    JOIN cg25_idea_pairs pair ON pair.owner_request=r.id AND pair.project_id=s.project_id
    JOIN knowledge_objects lo ON lo.id=pair.low_object AND lo.project_id=pair.project_id
        AND lo.current_revision_id=pair.low_revision
    JOIN knowledge_objects hi ON hi.id=pair.high_object AND hi.project_id=pair.project_id
        AND hi.current_revision_id=pair.high_revision
    WHERE s.project_id=?1 AND s.generation=s.consumed
    AND r.state='finished' AND pair.state IN ('resolved','failed') AND r.operation IN ({retired})"
    )
}

// Existing semantic rejections get one new job when structured repair is available.
const UNREPAIRED_REASONER_SOURCES: &str = "SELECT s.object_id
    FROM cg2_evolution_sources s
    JOIN cg2_evolution_projects p ON p.project_id=s.project_id
    JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id
        AND j.source_generation=s.generation AND j.project_generation=p.generation
    JOIN cg25_reasoner_requests r ON r.job_id=j.id AND r.project_id=s.project_id
    JOIN cg25_idea_pairs pair ON pair.owner_request=r.id
    JOIN knowledge_objects lo ON lo.id=pair.low_object AND lo.project_id=pair.project_id
        AND lo.current_revision_id=pair.low_revision
    JOIN knowledge_objects hi ON hi.id=pair.high_object AND hi.project_id=pair.project_id
        AND hi.current_revision_id=pair.high_revision
    JOIN json_each(r.partners) partner
    WHERE s.project_id=?1 AND s.generation=s.consumed AND j.state='partial'
    AND r.state='finished' AND pair.state='failed'
    AND json_extract(partner.value,'$.object')=CASE WHEN r.focus_object=pair.low_object
        THEN pair.high_object ELSE pair.low_object END
    AND coalesce(json_array_length(partner.value,'$.retry_feedback'),0)=0
    AND EXISTS(SELECT 1 FROM json_each(r.response,'$.outcome.rejections') rejection
        WHERE json_extract(rejection.value,'$.partner')=json_extract(partner.value,'$.object'))";

fn luna_citation_sources(c: &Connection, project: &str) -> rusqlite::Result<BTreeSet<String>> {
    let mut query = c.prepare(FAILED_LUNA_CITATIONS)?;
    let rows = query.query_map(
        params![project, crate::providers::graph_app::LEGACY_LUNA_EXTRACTOR],
        |row| row.get(0),
    )?;
    rows.collect()
}

fn p4_wire_sources(c: &Connection, project: &str) -> Result<BTreeSet<String>> {
    let mut query = c.prepare("SELECT e.payload FROM cg2_claim_relations e
        WHERE e.project_id=?1 AND json_extract(e.payload,'$.status')='deferred'
          AND ((json_extract(e.payload,'$.reason')='budget' AND json_extract(e.payload,'$.verifier.capability_version')=?2)
            OR (json_extract(e.payload,'$.reason')='invalid_schema' AND json_extract(e.payload,'$.verifier.capability_version')=?4))
          AND EXISTS(SELECT 1 FROM cg2_verification_attempts a
            WHERE a.run_id=json_extract(e.payload,'$.run') AND a.candidate_id=json_extract(e.payload,'$.observation.input.pair.id')
              AND a.state='finished' AND ((json_extract(a.accounting,'$.failure')='budget' AND json_extract(a.payload,'$.descriptor.capability_version')=?2)
                OR (json_extract(a.accounting,'$.failure')='invalid_schema' AND json_extract(a.payload,'$.descriptor.capability_version')=?4)))
          AND NOT EXISTS(SELECT 1 FROM cg2_verification_attempts a
            WHERE a.run_id=json_extract(e.payload,'$.run') AND a.candidate_id=json_extract(e.payload,'$.observation.input.pair.id')
              AND (a.state IN ('pending','uncertain') OR json_extract(a.payload,'$.descriptor.capability_version') IN (?3,?5)))")?;
    let rows = query.query_map(
        params![
            project,
            crate::providers::graph_app::LEGACY_LUNA_VERIFIER,
            crate::providers::graph_app::LUNA_VERIFIER,
            crate::providers::graph_app::PREVIOUS_MUSE_VERIFIER,
            crate::providers::graph_app::MUSE_VERIFIER
        ],
        |row| row.get::<_, String>(0),
    )?;
    let mut objects = BTreeSet::new();
    for raw in rows {
        let edge: Edge = decode(&raw?)?;
        if edge.origin == Origin::Model && current(c, &edge.observation.input).is_ok() {
            objects.insert(edge.observation.input.a.snapshot.key.object.0.clone());
            objects.insert(edge.observation.input.b.snapshot.key.object.0.clone());
        }
    }
    Ok(objects)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Pending,
    Running,
    Partial,
    Blocked,
    Deferred,
    Completed,
    Failed,
    Cancelled,
    Stale,
}
impl State {
    fn code(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Partial => "partial",
            Self::Blocked => "blocked",
            Self::Deferred => "deferred",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Stale => "stale",
        }
    }
    fn retryable(self) -> bool {
        matches!(self, Self::Pending | Self::Partial | Self::Deferred)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Cause {
    Created,
    Revision,
    Claims,
    MovedOut,
    MovedIn,
    Deleted,
    Initialized,
    Resumed,
    Archived,
    Availability,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SourceStamp {
    revision: String,
    membership: i64,
    publication: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Event {
    version: String,
    ontology: String,
    project: String,
    object: String,
    generation: i64,
    project_generation: i64,
    cause: Cause,
    epoch: String,
    source: Option<SourceStamp>,
    previous_revision: Option<String>,
    coalesced: i64,
}
#[derive(Clone, Serialize, Deserialize)]
struct Previous {
    source: SourceStamp,
    complete: Option<Extraction>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Plan {
    #[serde(default)]
    discovery: Option<serde_json::Value>,
    run: Option<String>,
    clocks: BTreeMap<String, i64>,
    coverage: Coverage,
    affected: Vec<String>,
    alignment: Vec<Alignment>,
    more_impact: bool,
    cached: usize,
    rejections_cached: usize,
    shared_deferred: usize,
    shared: Vec<SharedPair>,
    negative_cached: usize,
    review_required: usize,
}
#[derive(Clone, Serialize, Deserialize)]
struct SharedPair {
    run: String,
    candidate: String,
}
#[derive(Clone)]
struct Lease {
    id: String,
    attempt: i64,
    event: Event,
    plan: Option<Plan>,
    previous: Option<Previous>,
    archived: bool,
    enabled: bool,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
struct Diagnostic {
    #[serde(default)]
    discovery: Option<serde_json::Value>,
    reasons: BTreeSet<String>,
    alignment: Vec<Alignment>,
    affected: usize,
    stale: usize,
    human_preserved: usize,
    superseded: usize,
    retained: usize,
    provider_pairs_cached: usize,
    human_rejections_cached: usize,
    shared_deferred: usize,
    negative_cached: usize,
    verified: usize,
    review_required: usize,
    rejected: usize,
    deferred: usize,
    no_relation: usize,
    coverage: Option<Coverage>,
    classification_run: Option<String>,
    stage_requests: u32,
    estimated_cost_microusd: u64,
    negative_audit: Option<serde_json::Value>,
    index: Option<serde_json::Value>,
}
pub(crate) struct Pipeline<'a> {
    pub notices: Option<&'a tokio::sync::broadcast::Sender<Notice>>,
    pub extractor: Option<&'a dyn crate::graph_v2::claims::ClaimExtractor>,
    pub one: &'a dyn Provider,
    pub two: &'a dyn Provider,
    pub verifier: Option<&'a dyn Verifier>,
    pub embedding: Option<&'a dyn crate::graph_v2::embedding::Provider>,
    pub semantic: &'a Policy,
    pub retrieval: &'a retrieval::Policy,
    pub cloud_index: Option<IndexBudget>,
    pub stage: Option<&'a (dyn Fn(&'static str) + Sync)>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Notice {
    pub project: String,
    pub object: String,
    pub job: String,
    pub attempt: i64,
    pub state: State,
}
#[derive(Debug, Serialize)]
pub(crate) struct Progress {
    events: i64,
    pub(crate) dirty_sources: i64,
    pub(crate) incomplete_sources: i64,
    pub(crate) review_only_sources: i64,
    sources_without_complete_claims: i64,
    pub(crate) can_resume: bool,
    pub(crate) jobs: BTreeMap<String, i64>,
    recent: Vec<ProgressEntry>,
}

#[derive(Debug, Serialize)]
struct ProgressEntry {
    id: String,
    state: String,
    attempt: i64,
    event: Event,
    diagnostic: Option<Diagnostic>,
}

fn clock(c: &Connection, project: &str, object: &str) -> Result<Option<i64>> {
    Ok(c.query_row(
        "SELECT generation FROM cg2_evolution_sources WHERE project_id=?1 AND object_id=?2",
        params![project, object],
        |r| r.get(0),
    )
    .optional()?)
}
fn pair_key(input: &Input) -> String {
    let identity = |side: &crate::graph_v2::classification::ClaimSource| {
        (
            side.claim.id.0.clone(),
            side.snapshot.key.object.0.clone(),
            side.snapshot.key.revision.0.clone(),
            side.generation,
            side.publication.clone(),
        )
    };
    let mut ends = [identity(&input.a), identity(&input.b)];
    ends.sort();
    if crate::graph_v2::classification::muse_diagnostic_routing(&input.policy_version) {
        return fingerprint(&(
            VERSION,
            &input.policy_version,
            &input.a.snapshot.key.project.0,
            &input.project_epoch,
            ends,
        ));
    }
    fingerprint(&(
        VERSION,
        &input.a.snapshot.key.project.0,
        &input.project_epoch,
        ends,
    ))
}

fn project_clock(c: &Connection, project: &str) -> Result<(i64, String, bool)> {
    Ok(c.query_row(
        "SELECT e.generation,p.updated_at,p.archived_at IS NOT NULL
        FROM cg2_evolution_projects e JOIN projects p ON p.id=e.project_id WHERE p.id=?1",
        [project],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}
fn source(
    c: &Connection,
    project: &str,
    object: &str,
) -> Result<Option<(SourceStamp, Option<Extraction>)>> {
    let row: Option<(String, i64)> = c
        .query_row(
            "SELECT o.current_revision_id,COALESCE(g.generation,0)
        FROM knowledge_objects o LEFT JOIN cg2_membership_generation g ON g.object_id=o.id
        WHERE o.id=?1 AND o.project_id=?2 AND o.current_revision_id IS NOT NULL",
            params![object, project],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((revision, membership)) = row else {
        return Ok(None);
    };
    let input = current_source(c, project, object)?;
    let extraction = projection_in(c, &input)?.map(|p| p.extraction);
    let publication = extraction.as_ref().map(fingerprint);
    Ok(Some((
        SourceStamp {
            revision,
            membership,
            publication,
        },
        extraction,
    )))
}

fn fenced(c: &Connection, lease: &Lease, clocks: &BTreeMap<String, i64>) -> Result<bool> {
    let e = &lease.event;
    let (epoch, updated, _) = project_clock(c, &e.project)?;
    let owner:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_evolution_jobs WHERE id=?1 AND attempt=?2 AND state='running')",
        params![lease.id,lease.attempt],|r|r.get(0))?;
    if !owner
        || epoch != e.project_generation
        || updated != e.epoch
        || clock(c, &e.project, &e.object)? != Some(e.generation)
    {
        return Ok(false);
    }
    for (object, expected) in clocks {
        if clock(c, &e.project, object)? != Some(*expected) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A durable, project-scoped watermark, advanced only by source/projection/vector
/// changes. Delta scheduling and model/human relation outcomes cannot advance it.
/// O(1): no source bodies or vector blobs are scanned on a processing-status poll.
pub(super) fn discovery_frontier(c: &Connection, project: &str) -> Result<String> {
    let (generation, epoch): (i64, i64) = c
        .query_row(
            "SELECT generation,discovery_epoch FROM cg2_evolution_projects WHERE project_id=?1",
            [project],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((0, 0));
    Ok(fingerprint(&(
        "cg2.discovery.2",
        project,
        generation,
        epoch,
    )))
}

fn discovery_delta_pending(c: &Connection, project: &str) -> Result<bool> {
    let frontier = match discovery_frontier(c, project) {
        Ok(f) => f,
        Err(Error::Domain(Failure::Budget)) => return Ok(false),
        Err(e) => return Err(e),
    };
    Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_evolution_sources s
        JOIN cg2_evolution_projects ep ON ep.project_id=s.project_id
        JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id AND j.source_generation=s.generation AND j.project_generation=ep.generation
        JOIN knowledge_objects o ON o.id=s.object_id AND o.project_id=s.project_id
        JOIN cg2_claim_projections p ON p.object_id=o.id AND p.project_id=o.project_id AND p.revision_id=o.current_revision_id
        LEFT JOIN cg2_discovery_frontiers f ON f.project_id=s.project_id AND f.object_id=s.object_id
        WHERE s.project_id=?1 AND j.plan IS NOT NULL AND json_extract(p.payload,'$.status')='complete'
        AND (f.frontier IS NULL OR f.frontier<>?2)
        AND NOT EXISTS(SELECT 1 FROM cg2_discovery_deltas d WHERE d.project_id=s.project_id AND d.object_id=s.object_id AND d.frontier=?2))",
        params![project,frontier],|r|r.get(0))?)
}

impl CaptureStore {
    pub(crate) fn enroll_evolution(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                c.execute(
                    "INSERT OR IGNORE INTO cg2_evolution_projects(project_id) VALUES(?1)",
                    [project],
                )?;
                c.execute(
                    "INSERT OR IGNORE INTO cg2_evolution_sources(project_id,object_id,cause)
                SELECT project_id,id,'initialized' FROM knowledge_objects WHERE project_id=?1",
                    [project],
                )?;
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// Only the exclusive native owner may call recovery at startup. A newer
    /// lease fences any older worker. The checkpointed P3/P4 ledgers own resend decisions.
    pub(crate) fn recover_evolution(&self, project: &str) -> Result<usize> {
        self.journaled_write(|w| w.domain(|c| {
            c.execute("UPDATE cg2_evolution_attempts SET state='interrupted' WHERE state='running'
                AND job_id IN (SELECT id FROM cg2_evolution_jobs WHERE project_id=?1 AND state='running')",[project])?;
            Ok(c.execute("UPDATE cg2_evolution_jobs SET state='pending',due=0
                WHERE project_id=?1 AND state='running'",[project])?)
        })).map_err(JournaledError::flatten)
    }

    fn claim_evolution(
        &self,
        project: &str,
        now: i64,
        prioritize_extraction: bool,
        max_running: usize,
    ) -> Result<Option<Lease>> {
        self.journaled_write(|w| w.domain(|c| {
            let (project_generation,epoch,archived)=project_clock(c,project)?;
            // At most `max_running` leases per project (1 = CGv2), never two
            // running jobs for the same source object.
            let running:i64=c.query_row("SELECT count(*) FROM cg2_evolution_jobs WHERE project_id=?1 AND state='running'",[project],|r|r.get(0))?;
            if running>=max_running.max(1) as i64 {return Ok(None);}
            c.execute("UPDATE cg2_evolution_jobs AS j SET state='stale' WHERE j.project_id=?1
                AND j.state IN ('pending','partial','deferred','blocked') AND
                (j.project_generation<>?2 OR j.source_generation<>(SELECT s.generation FROM cg2_evolution_sources s WHERE s.project_id=j.project_id AND s.object_id=j.object_id))",
                params![project,project_generation])?;
            loop {
            // While queued sources still need indexing, only they (and sources still lacking claims) are
            // leased. A source with a finished index never plans against a mostly unindexed project and
            // spends its bounded attempts on gaps that close within moments; the wait is bounded because
            // an unindexable source ends its own three attempts and leaves the list.
            let unindexed = if prioritize_extraction {
                super::graph_v2_index::unindexed_sources(c, project, UNINDEXED_PRIORITY)
                    .map_err(|_| Error::Domain(Failure::Unavailable))?
            } else { Vec::new() };
            let blocking=unindexed.len() as i64;
            let unindexed=encode(&unindexed)?;
            let row:Option<(String,i64,i64,String,Option<String>)>=c.query_row(
                "SELECT s.object_id,s.generation,s.consumed,s.cause,s.previous
                 FROM cg2_evolution_sources s WHERE s.project_id=?1 AND s.generation>s.consumed
                 AND NOT EXISTS(SELECT 1 FROM cg2_evolution_jobs j WHERE j.project_id=s.project_id AND j.object_id=s.object_id
                 AND j.source_generation=s.generation AND j.project_generation=?2 AND j.due>?3)
                 AND NOT EXISTS(SELECT 1 FROM cg2_evolution_jobs r WHERE r.project_id=s.project_id AND r.object_id=s.object_id AND r.state='running')
                 AND (?6=0 OR s.object_id IN (SELECT value FROM json_each(?5)) OR EXISTS(
                    SELECT 1 FROM knowledge_objects o WHERE o.project_id=s.project_id AND o.id=s.object_id
                    AND NOT EXISTS(SELECT 1 FROM cg2_claim_projections p WHERE p.project_id=o.project_id
                        AND p.object_id=o.id AND p.revision_id=o.current_revision_id
                        AND json_extract(p.payload,'$.status')='complete')))
                 ORDER BY CASE WHEN ?4 AND EXISTS(
                    SELECT 1 FROM knowledge_objects o WHERE o.project_id=s.project_id AND o.id=s.object_id
                    AND NOT EXISTS(SELECT 1 FROM cg2_claim_projections p WHERE p.project_id=o.project_id
                        AND p.object_id=o.id AND p.revision_id=o.current_revision_id
                        AND json_extract(p.payload,'$.status')='complete')) THEN 0 ELSE 1 END,
                    CASE WHEN s.object_id IN (SELECT value FROM json_each(?5)) THEN 0 ELSE 1 END,
                    s.consumed DESC,s.object_id LIMIT 1",
                params![project,project_generation,now,prioritize_extraction,unindexed,blocking],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional()?;
            let Some((object,generation,consumed,cause,previous))=row else {return Ok(None);};
            let previous:Option<Previous>=previous.map(|raw|decode(&raw)).transpose()?;
            let (source,invalid)=match source(c,project,&object) {
                Ok(value)=>(value.map(|(stamp,_)|stamp),false),
                Err(Error::Projection(_))=>(None,true),
                Err(error)=>return Err(error),
            };
            let enabled=has_embedding(c,project)? && !invalid;
            let event=Event{version:VERSION.into(),ontology:ONTOLOGY_VERSION.into(),project:project.into(),object,
                generation,project_generation,epoch:epoch.clone(),cause:decode(&encode(&cause)?)?,
                previous_revision:previous.as_ref().map(|p|p.source.revision.clone()),source,
                coalesced:(generation-consumed-1).max(0)};
            let id=fingerprint(&(VERSION,project,&event.object,generation,project_generation));
            let prior:Option<(i64,Option<String>)>=c.query_row("SELECT attempt,plan FROM cg2_evolution_jobs WHERE id=?1",
                [&id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
            let (attempt,plan)=prior.unwrap_or((0,None));
            if attempt>=MAX_ATTEMPTS {
                c.execute("UPDATE cg2_evolution_jobs SET state='failed',diagnostic=?2 WHERE id=?1",params![id,
                    encode(&Diagnostic{reasons:BTreeSet::from(["attempt_limit".into()]),..Default::default()})?])?;
                c.execute("UPDATE cg2_evolution_sources SET consumed=generation WHERE project_id=?1 AND object_id=?2",params![project,event.object])?;
                // This source is terminal, but other sources may still be queued.
                continue;
            }

            let attempt=attempt+1;
            c.execute("INSERT INTO cg2_evolution_jobs(id,project_id,object_id,source_generation,project_generation,state,attempt,snapshot)
                VALUES(?1,?2,?3,?4,?5,'running',?6,?7) ON CONFLICT(id) DO UPDATE SET state='running',attempt=excluded.attempt",
                params![id,project,event.object,generation,project_generation,attempt,encode(&event)?])?;
            c.execute("INSERT INTO cg2_evolution_attempts VALUES(?1,?2,'running',NULL)",params![id,attempt])?;
            return Ok(Some(Lease{id,attempt,event,plan:plan.map(|raw|decode(&raw)).transpose()?,previous,archived,enabled}));
            }
        })).map_err(JournaledError::flatten)
    }

    /// Running jobs whose source still lacks a complete current claim projection.
    fn running_preparation_jobs(&self, project: &str) -> Result<usize> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let count: i64 = c.query_row(
            "SELECT count(*) FROM cg2_evolution_jobs j JOIN knowledge_objects o ON o.id=j.object_id AND o.project_id=j.project_id
             WHERE j.project_id=?1 AND j.state='running' AND NOT EXISTS(SELECT 1 FROM cg2_claim_projections p
               WHERE p.project_id=o.project_id AND p.object_id=o.id AND p.revision_id=o.current_revision_id
               AND json_extract(p.payload,'$.status')='complete')",
            [project], |r| r.get(0))?;
        Ok(count as usize)
    }

    /// Whether the job that owns a pair's classification is still running.
    fn pair_owner_running(&self, run: &str, candidate: &str) -> Result<bool> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        Ok(c.query_row(
            "SELECT EXISTS(SELECT 1 FROM cg2_evolution_pairs p JOIN cg2_evolution_jobs j ON j.id=p.job_id
             WHERE p.run_id=?1 AND p.candidate_id=?2 AND j.state='running')",
            params![run, candidate], |r| r.get(0))?)
    }

    fn checkpoint_evolution(&self, lease: &Lease, plan: &Plan, inputs: &[Input]) -> Result<bool> {
        self.journaled_write(|w| {
            w.domain(|c| {
                if !fenced(c, lease, &plan.clocks)? {
                    return Ok(false);
                }
                let frontier = plan.discovery.as_ref().and_then(|d| d.get("frontier")).and_then(|v| v.as_str()).ok_or(Failure::Stale)?;
                c.execute("INSERT INTO cg2_discovery_frontiers VALUES(?1,?2,'cg2.discovery.2',?3)
                    ON CONFLICT(project_id,object_id) DO UPDATE SET version=excluded.version,frontier=excluded.frontier",
                    params![lease.event.project,lease.event.object,frontier])?;
                c.execute(
                    "UPDATE cg2_evolution_jobs SET plan=?2 WHERE id=?1",
                    params![lease.id, encode(plan)?],
                )?;
                if let Some(run) = &plan.run {
                    for input in inputs {
                        c.execute(
                            "INSERT INTO cg2_evolution_pairs VALUES(?1,?2,?3,?4)
                             ON CONFLICT(id) DO UPDATE SET job_id=excluded.job_id,
                             run_id=excluded.run_id,candidate_id=excluded.candidate_id",
                            params![pair_key(input), lease.id, run, input.pair.id],
                        )?;
                    }
                }
                Ok(true)
            })
        })
        .map_err(JournaledError::flatten)
    }

    fn finish_evolution(
        &self,
        lease: &Lease,
        now: i64,
        state: State,
        mut diagnostic: Diagnostic,
        plan: Option<&Plan>,
        immediate_yield: bool,
    ) -> Result<State> {
        self.journaled_write(|w| w.domain(|c| {
            let event=&lease.event;
            let empty=BTreeMap::new();
            let state=if fenced(c,lease,plan.map_or(&empty,|p|&p.clocks))? {state} else {
                diagnostic.reasons.insert("source_or_lease_changed".into());
                State::Stale
            };
            let retry=state.retryable() && lease.attempt<MAX_ATTEMPTS;
            // `Pending` is a deliberate yield after indexing, not a failure. In
            // the Phase 0b pipeline it is immediately eligible again; backoff
            // remains for genuine partial or deferred outcomes.
            let due=if retry && !(immediate_yield && state==State::Pending) {now.saturating_add(2_i64.pow(lease.attempt as u32))}else{0};
            let encoded=encode(&diagnostic)?;
            let changed=c.execute("UPDATE cg2_evolution_jobs SET state=?3,due=?4,diagnostic=?5 WHERE id=?1 AND attempt=?2 AND state='running'",
                params![lease.id,lease.attempt,state.code(),due,encoded])?;
            if changed==0 {return Ok(State::Stale);}
            c.execute("UPDATE cg2_evolution_attempts SET state=?3,diagnostic=?4 WHERE job_id=?1 AND attempt=?2",
                params![lease.id,lease.attempt,state.code(),encoded])?;
            let current_focus=clock(c,&event.project,&event.object)?==Some(event.generation);
            if current_focus && state==State::Stale {
                // A dependency or project epoch changed while the focus remained still.
                c.execute("UPDATE cg2_evolution_sources SET generation=generation+1 WHERE project_id=?1 AND object_id=?2",
                    params![event.project,event.object])?;
            } else if current_focus {
                let prior=if let Ok(Some((stamp,Some(extraction))))=source(c,&event.project,&event.object) {
                    if extraction.status==ExtractionStatus::Complete {Some(encode(&Previous{source:stamp,complete:Some(extraction)})?)}else{None}
                }else{None};
                c.execute("UPDATE cg2_evolution_sources SET consumed=CASE WHEN ?4 THEN consumed ELSE generation END,previous=COALESCE(?3,previous)
                    WHERE project_id=?1 AND object_id=?2",params![event.project,event.object,prior,retry])?;
            }
            Ok(state)
        })).map_err(JournaledError::flatten)
    }

    /// A fresh interactive run may resume a cancelled lease with its
    /// existing plan and attempt ledger. Unknown provider work isn't resent.
    pub(crate) fn resume_cancelled_evolution(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                c.execute(
                    "UPDATE cg2_evolution_sources AS s SET consumed=generation-1
                WHERE s.project_id=?1 AND EXISTS (
                    SELECT 1 FROM cg2_evolution_jobs j
                    JOIN cg2_evolution_projects p ON p.project_id=j.project_id
                    WHERE j.project_id=s.project_id AND j.object_id=s.object_id
                    AND j.source_generation=s.generation AND j.project_generation=p.generation
                    AND j.state='cancelled' AND j.attempt<?2
                )",
                    params![project, MAX_ATTEMPTS],
                )?;
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) fn truncated_muse_sources(&self, project: &str) -> Result<BTreeSet<String>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut query = c.prepare(TRUNCATED_MUSE_SOURCES)?;
        let rows = query.query_map(
            params![project, crate::providers::graph_app::CAPPED_MUSE_EXTRACTOR],
            |row| row.get(0),
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn resume_truncated_muse(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| w.domain(|c| {
            c.execute(&format!("UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                WHERE project_id=?1 AND generation=consumed AND object_id IN ({TRUNCATED_MUSE_SOURCES})"),
                params![project, crate::providers::graph_app::CAPPED_MUSE_EXTRACTOR])?;
            Ok(())
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn luna_citation_recovery_sources(&self, project: &str) -> Result<BTreeSet<String>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        Ok(luna_citation_sources(&c, project)?)
    }

    /// A new adapter identity may retry only an explicitly rejected response.
    /// Never erase attempts, reopen unknown dispatches, or reset the old budget.
    pub(crate) fn resume_luna_citations(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| w.domain(|c| {
            c.execute(&format!("UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                WHERE project_id=?1 AND generation=consumed AND object_id IN ({FAILED_LUNA_CITATIONS})"),
                params![project, crate::providers::graph_app::LEGACY_LUNA_EXTRACTOR])?;
            Ok(())
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn resume_previous_drex_model_failures(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                let args = params![project, crate::graph_v2::drex_calibration::PREVIOUS_MODEL];
                c.execute(
                    &format!(
                        "UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                        WHERE project_id=?1 AND generation=consumed AND object_id IN
                        (SELECT object_id FROM ({FAILED_PREVIOUS_DREX_PAIRS}))"
                    ),
                    args,
                )?;
                c.execute(
                    &format!(
                        "DELETE FROM cg2_evolution_pairs WHERE id IN
                        (SELECT id FROM ({FAILED_PREVIOUS_DREX_PAIRS}))"
                    ),
                    args,
                )?;
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) fn reasoner_repair_available(&self, project: &str) -> Result<bool> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        Ok(c.query_row(
            &format!(
                "SELECT EXISTS({UNREPAIRED_REASONER_SOURCES} UNION {})",
                outdated_reasoner_sources()
            ),
            [project],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn resume_unrepaired_reasoner_sources(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                c.execute(
                    &format!(
                        "UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                        WHERE project_id=?1 AND object_id IN ({UNREPAIRED_REASONER_SOURCES} UNION {})",
                        outdated_reasoner_sources()
                    ),
                    [project],
                )?;
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) fn resume_p4_wire_failures(&self, project: &str) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                for object in p4_wire_sources(c, project)? {
                    c.execute(
                        "UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                    WHERE project_id=?1 AND object_id=?2 AND generation=consumed",
                        params![project, object],
                    )?;
                }
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) fn retry_evolution(&self, project: &str, object: &str) -> Result<bool> {
        self.journaled_write(|w|w.domain(|c| {
            // Reopen the existing identity/plan only. An ambiguous provider attempt stays ambiguous.
            let changed=c.execute("UPDATE cg2_evolution_sources SET consumed=generation-1 WHERE project_id=?1 AND object_id=?2
                AND EXISTS(SELECT 1 FROM cg2_evolution_jobs j WHERE j.project_id=?1 AND j.object_id=?2
                    AND j.source_generation=cg2_evolution_sources.generation AND j.state IN ('blocked','cancelled','deferred','partial','failed')
                    AND j.attempt<?3)",params![project,object,MAX_ATTEMPTS])?;
            if changed>0 {
                c.execute("UPDATE cg2_evolution_jobs SET due=0 WHERE project_id=?1 AND object_id=?2 AND state IN ('blocked','cancelled','deferred','partial','failed')",
                    params![project,object])?;
            }
            Ok(changed>0)
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn evolution_progress(&self, project: &str) -> Result<Progress> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let events = c.query_row(
            "SELECT events FROM cg2_evolution_projects WHERE project_id=?1",
            [project],
            |r| r.get(0),
        )?;
        let (dirty_sources, incomplete_sources, sources_without_complete_claims) =
            source_progress(&c, project)?;
        // Suggested/review-required decisions do not imply unfinished inference. Keep
        // the worker's partial state and retry policy; expose a separate display count.
        let mut review_jobs = c.prepare(
            "SELECT j.diagnostic FROM cg2_evolution_sources s
             JOIN cg2_evolution_projects p ON p.project_id=s.project_id
             JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id
               AND j.source_generation=s.generation AND j.project_generation=p.generation
             WHERE s.project_id=?1 AND s.generation=s.consumed AND j.state='partial'",
        )?;
        let diagnostics = review_jobs.query_map([project], |r| r.get::<_, String>(0))?;
        let mut review_only_sources = 0;
        for raw in diagnostics {
            let diagnostic: Diagnostic = decode(&raw?)?;
            if diagnostic.review_required > 0
                && diagnostic.reasons.is_empty()
                && diagnostic.deferred == 0
                && diagnostic.shared_deferred == 0
                && diagnostic
                    .coverage
                    .as_ref()
                    .is_some_and(|coverage| !coverage.incomplete())
            {
                review_only_sources += 1;
            }
        }
        // Read-only availability: a late vector can create work without a source
        // clock change. The GUI must allow disclosure/Run before enqueueing it.
        let discovery_pending = dirty_sources == 0 && discovery_delta_pending(&c, project)?;
        let previous_drex_model_failed = c.query_row(
            &format!("SELECT EXISTS({FAILED_PREVIOUS_DREX_PAIRS})"),
            params![project, crate::graph_v2::drex_calibration::PREVIOUS_MODEL],
            |row| row.get::<_, bool>(0),
        )?;
        let can_resume = discovery_pending
            || previous_drex_model_failed
            || dirty_sources > 0
            || !luna_citation_sources(&c, project)?.is_empty()
            || !p4_wire_sources(&c, project)?.is_empty()
            || c.query_row(
                "SELECT EXISTS(SELECT 1 FROM cg2_evolution_sources s
             JOIN cg2_evolution_projects p ON p.project_id=s.project_id
             JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id
                    AND j.source_generation=s.generation AND j.project_generation=p.generation
             WHERE s.project_id=?1 AND j.state='cancelled' AND j.attempt<?2)",
                params![project, MAX_ATTEMPTS],
                |row| row.get::<_, bool>(0),
            )?;
        let mut counts = c.prepare(
            "SELECT state,count(*) FROM cg2_evolution_jobs WHERE project_id=?1 GROUP BY state",
        )?;
        let jobs = counts
            .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut latest=c.prepare("SELECT id,state,attempt,snapshot,diagnostic FROM cg2_evolution_jobs WHERE project_id=?1 ORDER BY rowid DESC LIMIT 32")?;
        let rows = latest.query_map([project], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        let recent = rows
            .map(|row| {
                let (id, state, attempt, event, diagnostic) = row?;
                Ok(ProgressEntry {
                    id,
                    state,
                    attempt,
                    event: decode(&event)?,
                    diagnostic: diagnostic.map(|raw| decode(&raw)).transpose()?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Progress {
            events,
            dirty_sources,
            incomplete_sources,
            review_only_sources,
            sources_without_complete_claims,
            can_resume,
            jobs,
            recent,
        })
    }
}

pub(super) fn source_progress(c: &Connection, project: &str) -> rusqlite::Result<(i64, i64, i64)> {
    c.query_row(
        "SELECT count(*) FILTER (WHERE s.generation>s.consumed),
                count(*) FILTER (WHERE s.generation=s.consumed AND
                    j.state IN ('failed','blocked','partial','deferred','cancelled','pending','running')),
                count(*) FILTER (WHERE s.generation=s.consumed AND j.state IN ('blocked','deferred') AND
                    EXISTS (SELECT 1 FROM json_each(j.diagnostic,'$.reasons') WHERE value='claims_incomplete'))
         FROM cg2_evolution_sources s
         JOIN cg2_evolution_projects p ON p.project_id=s.project_id
         LEFT JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id
               AND j.source_generation=s.generation AND j.project_generation=p.generation
         WHERE s.project_id=?1",
        [project],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
}

fn incident(
    c: &Connection,
    project: &str,
    object: &str,
    after: &str,
    limit: usize,
) -> Result<Vec<Edge>> {
    let mut query = c.prepare(
        "SELECT payload FROM cg2_claim_relations
        WHERE project_id=?1 AND (object_low=?2 OR object_high=?2) AND id>?3 ORDER BY id LIMIT ?4",
    )?;
    let rows = query.query_map(params![project, object, after, limit as i64], |r| {
        r.get::<_, String>(0)
    })?;
    rows.map(|r| decode(&r?)).collect()
}

fn note(d: &mut Diagnostic, reason: &str) {
    d.reasons.insert(reason.into());
}

impl CaptureStore {
    /// Called only inside an interactive authorized run. Never mutates old plans
    /// or dispatches a provider; existing pair ownership/unknown-attempt guards
    /// still decide whether any downstream call is eligible.
    pub(crate) fn refresh_discovery_deltas(&self, project: &str) -> Result<usize> {
        // Most worker steps have queued work: avoid even a no-op journal write.
        {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            let busy:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_evolution_sources WHERE project_id=?1 AND generation>consumed) OR EXISTS(SELECT 1 FROM cg2_evolution_jobs WHERE project_id=?1 AND state='running')",[project],|r|r.get(0))?;
            if busy {
                return Ok(0);
            }
        }
        self.journaled_write(|w| w.domain(|c| {
            let (_,_,archived)=project_clock(c,project)?;
            if archived {return Ok(0);}
            let busy:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_evolution_sources WHERE project_id=?1 AND generation>consumed)
                OR EXISTS(SELECT 1 FROM cg2_evolution_jobs WHERE project_id=?1 AND state='running')",[project],|r|r.get(0))?;
            if busy {return Ok(0);}
            let frontier=discovery_frontier(c,project)?;
            let mut q=c.prepare("SELECT s.object_id,s.generation FROM cg2_evolution_sources s
                JOIN cg2_evolution_projects ep ON ep.project_id=s.project_id
                JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id AND j.source_generation=s.generation AND j.project_generation=ep.generation
                JOIN knowledge_objects o ON o.id=s.object_id AND o.project_id=s.project_id
                JOIN cg2_claim_projections p ON p.object_id=o.id AND p.project_id=o.project_id AND p.revision_id=o.current_revision_id
                LEFT JOIN cg2_discovery_frontiers f ON f.project_id=s.project_id AND f.object_id=s.object_id
                WHERE s.project_id=?1 AND j.plan IS NOT NULL AND json_extract(p.payload,'$.status')='complete'
                AND (f.frontier IS NULL OR f.frontier<>?2) ORDER BY s.object_id LIMIT 500")?;
            let rows=q.query_map(params![project,frontier],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let mut count=0;
            for (object,generation) in rows {
                let added=c.execute("INSERT OR IGNORE INTO cg2_discovery_deltas VALUES(?1,?2,?3,?4,'cg2.discovery.2')",params![project,object,frontier,generation+1])?;
                if added>0 {
                    c.execute("UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed' WHERE project_id=?1 AND object_id=?2 AND generation=?3",params![project,object,generation])?;
                    count+=1;
                }
            }
            Ok(count)
        })).map_err(JournaledError::flatten)
    }
    pub(crate) fn evolution_impact_page(
        &self,
        project: &str,
        object: &str,
        after: &str,
        limit: usize,
    ) -> Result<Vec<Edge>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        incident(&c, project, object, after, limit.clamp(1, 128))
    }

    fn invalidate_impacts(&self, lease: &Lease, d: &mut Diagnostic) -> Result<(Vec<Edge>, bool)> {
        // One bounded page per transaction. Every incident record is visited,
        // including when one object pair spans multiple read API pages.
        let mut cursor = String::new();
        let mut affected = Vec::new();
        loop {
            let page = self
                .journaled_write(|w| {
                    w.domain(|c| {
                        if !fenced(c, lease, &BTreeMap::new())? {
                            return Err(Failure::Stale.into());
                        }
                        let mut page =
                            incident(c, &lease.event.project, &lease.event.object, &cursor, 128)?;
                        for edge in &mut page {
                            if !matches!(
                                edge.status,
                                Status::Stale | Status::Superseded | Status::Rejected
                            ) && current(c, &edge.observation.input).is_err()
                            {
                                let version = edge.version;
                                edge.status = if edge.origin == Origin::User {
                                    Status::ReviewRequired
                                } else {
                                    Status::Stale
                                };
                                if edge.reason != Reason::Stale || edge.origin != Origin::User {
                                    edge.reason = Reason::Stale;
                                    edge.decision_origin = Origin::System;
                                    persist(c, edge, Some(version))?;
                                }
                            }
                        }
                        Ok::<_, Error>(page)
                    })
                })
                .map_err(JournaledError::flatten)?;
            let last = page.len() < 128;
            for edge in page {
                cursor = edge.id.clone();
                d.affected += 1;
                d.stale += usize::from(edge.status == Status::Stale);
                d.human_preserved += usize::from(edge.origin == Origin::User);
                if affected.len() < MAX_IMPACT && edge.status != Status::Superseded {
                    affected.push(edge);
                }
            }
            if last {
                break;
            }
        }
        Ok((affected, d.affected > MAX_IMPACT))
    }

    fn add_impact_candidates(
        &self,
        lease: &Lease,
        discovery: &mut retrieval::Discovery,
        edges: &[Edge],
    ) -> Result<()> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        if !fenced(&c, lease, &BTreeMap::new())? {
            return Err(Failure::Stale.into());
        }
        let event = &lease.event;
        let Some((focus, Some(focus_claims))) = source(&c, &event.project, &event.object)? else {
            return Ok(());
        };
        let stamp = discovery.stamp.as_mut().ok_or(Failure::InvalidSource)?;
        let mut pairs: BTreeSet<Pair> = discovery
            .candidates
            .iter()
            .map(|row| row.pair.clone())
            .collect();
        let mut neighbors = BTreeSet::new();
        for edge in edges {
            let (a, b) = edge.endpoints();
            neighbors.insert(if a == event.object { b } else { a });
        }
        for (rank, target) in neighbors.into_iter().enumerate() {
            let Some((other, Some(other_claims))) = source(&c, &event.project, target)? else {
                continue;
            };
            if other_claims.status != ExtractionStatus::Complete {
                discovery.partial_claims = true;
                continue;
            }
            stamp.objects.insert(
                target.into(),
                (other.revision.clone(), other.membership, other.publication),
            );
            for a in &focus_claims.claims {
                for b in &other_claims.claims {
                    let pair = Pair {
                        focus: Endpoint {
                            object: event.object.clone(),
                            revision: focus.revision.clone(),
                            claim: Some(a.id.0.clone()),
                        },
                        other: Endpoint {
                            object: target.to_string(),
                            revision: other.revision.clone(),
                            claim: Some(b.id.0.clone()),
                        },
                    };
                    if !pairs.insert(pair.clone()) {
                        continue;
                    }
                    if discovery.candidates.len() >= MAX_CANDIDATES {
                        discovery.partial_budget = true;
                        return Ok(());
                    }
                    discovery.candidates.push(Candidate {
                        pair,
                        channels: BTreeMap::from([(Channel::Graph, rank + 1)]),
                        score: 0.0,
                    });
                    *discovery.channel_hits.entry(Channel::Graph).or_default() += 1;
                }
            }
        }
        Ok(())
    }

    fn unresolved_object_only(
        &self,
        lease: &Lease,
        discovery: &retrieval::Discovery,
    ) -> Result<usize> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let event = &lease.event;
        let Some((_, Some(focus))) = source(&c, &event.project, &event.object)? else {
            return Err(Failure::Stale.into());
        };
        let mut nominated = BTreeMap::<&str, usize>::new();
        let mut object_only = BTreeSet::new();
        for candidate in &discovery.candidates {
            let target = candidate.pair.other.object.as_str();
            if candidate.pair.focus.claim.is_some() && candidate.pair.other.claim.is_some() {
                *nominated.entry(target).or_default() += 1;
            } else {
                object_only.insert(target);
            }
        }
        let mut unresolved = 0;
        for target in object_only {
            let complete = source(&c, &event.project, target)?
                .and_then(|(_, claims)| claims)
                .filter(|claims| claims.status == ExtractionStatus::Complete);
            let covered = complete.is_some_and(|target_claims| {
                focus
                    .claims
                    .len()
                    .saturating_mul(target_claims.claims.len())
                    <= *nominated.get(target).unwrap_or(&0)
            });
            unresolved += usize::from(!covered);
        }
        Ok(unresolved)
    }

    fn supersede_revalidated(
        &self,
        lease: &Lease,
        plan: &Plan,
        old: &Edge,
        new: &Edge,
    ) -> Result<bool> {
        if old.id == new.id
            || old.status != Status::Stale
            || old.origin != Origin::Model
            || new.origin != Origin::Model
            || new.status != Status::Verified
            || old.endpoints() != new.endpoints()
            || (old.kind != new.kind
                && new.kind != crate::graph_v2::ontology::RelationKind::Supersedes)
        {
            return Ok(false);
        }
        let old_input = &old.observation.input;
        let new_input = &new.observation.input;
        for before in [&old_input.a, &old_input.b] {
            let after = if new_input.a.snapshot.key.object == before.snapshot.key.object {
                &new_input.a
            } else {
                &new_input.b
            };
            if !align(Some(&before.extraction), Some(&after.extraction))
                .iter()
                .any(|item| {
                    item.old.as_ref() == Some(&before.claim.id)
                        && item.new.as_ref() == Some(&after.claim.id)
                })
            {
                return Ok(false);
            }
        }
        self.journaled_write(|w| {
            w.domain(|c| {
                if !fenced(c, lease, &plan.clocks)? {
                    return Ok(false);
                }
                let Some(mut old_current) = load_edge(c, &old.id)? else {
                    return Ok(false);
                };
                let Some(new_current) = load_edge(c, &new.id)? else {
                    return Ok(false);
                };
                if old_current.version != old.version
                    || new_current.version != new.version
                    || current(c, &new_current.observation.input).is_err()
                {
                    return Ok(false);
                }
                old_current.status = Status::Superseded;
                old_current.reason = Reason::Revalidated;
                old_current.superseded_by = Some(new.id.clone());
                old_current.decision_origin = Origin::System;
                persist(c, &mut old_current, Some(old.version))?;
                Ok(true)
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) async fn step_evolution(
        &self,
        project: &str,
        now: i64,
        pipeline: &Pipeline<'_>,
        stop: &AtomicBool,
    ) -> Result<Option<State>> {
        self.step_evolution_with(project, now, pipeline, stop, &Schedule::serial())
            .await
    }

    /// CGv2.5 Phase 0. S1, S2, P1, embedding and verification requests share a
    /// provider-aware in-flight ceiling, and verification of a candidate starts
    /// as soon as its classification settles. With `schedule.max_running > 1`
    /// several source jobs hold leases at once (Phase 0b); each still has its
    /// own fence, plan and attempt ledger.
    pub(crate) async fn step_evolution_with(
        &self,
        project: &str,
        now: i64,
        pipeline: &Pipeline<'_>,
        stop: &AtomicBool,
        schedule: &Schedule,
    ) -> Result<Option<State>> {
        if schedule.scoped_discovery {
            self.refresh_scoped_reconciliation(project)?;
        } else {
            self.refresh_discovery_deltas(project)?;
        }
        let mut prioritize = pipeline.cloud_index.is_some() && pipeline.extractor.is_some();
        if prioritize && schedule.pipelining() {
            // Keep at least half of the job slots for sources that are already
            // extracted, so discovery and classification never wait for the
            // whole project to finish P1.
            prioritize = self.running_preparation_jobs(project)? * 2 < schedule.max_running;
        }
        let Some(lease) = self.claim_evolution(project, now, prioritize, schedule.max_running)?
        else {
            return Ok(None);
        };
        let mut diagnostic = Diagnostic::default();
        let mut plan = lease.plan.clone();
        let result = self
            .run_evolution(&lease, pipeline, stop, &mut plan, &mut diagnostic, schedule)
            .await;
        let state = match result {
            Ok(state) => state,
            Err(Error::Domain(Failure::Stale)) => State::Stale,
            Err(Error::Domain(Failure::Budget)) => {
                note(&mut diagnostic, "budget");
                State::Deferred
            }
            Err(
                Error::Project(_) | Error::Projection(_) | Error::Domain(Failure::InvalidSource),
            ) => {
                note(&mut diagnostic, "source_or_projection_unavailable");
                State::Deferred
            }
            Err(_) => {
                note(&mut diagnostic, "native_stage_failed");
                State::Failed
            }
        };
        let state = self.finish_evolution(
            &lease,
            now,
            state,
            diagnostic,
            plan.as_ref(),
            schedule.pipelining(),
        )?;
        if schedule.scoped_discovery {
            self.refresh_scoped_reconciliation(project)?;
        } else {
            self.refresh_discovery_deltas(project)?;
        }
        if let Some(notices) = pipeline.notices {
            let _ = notices.send(Notice {
                project: lease.event.project,
                object: lease.event.object,
                job: lease.id,
                attempt: lease.attempt,
                state,
            });
        }
        Ok(Some(state))
    }

    async fn run_evolution(
        &self,
        lease: &Lease,
        pipeline: &Pipeline<'_>,
        stop: &AtomicBool,
        plan: &mut Option<Plan>,
        d: &mut Diagnostic,
        schedule: &Schedule,
    ) -> Result<State> {
        let limiter = &schedule.limiter;
        let stage = |name| {
            if let Some(notify) = pipeline.stage {
                notify(name);
            }
        };
        stage("updating");
        let e = &lease.event;
        let (impacts, overflow) = {
            let _guard = schedule.plan_lock.lock().await;
            self.invalidate_impacts(lease, d)?
        };
        if stop.load(Ordering::Relaxed) {
            note(d, "cancelled");
            return Ok(State::Cancelled);
        }
        if lease.archived {
            note(d, "project_archived");
            return Ok(State::Blocked);
        }
        if !lease.enabled {
            note(d, "graph_paused_or_invalid_projection");
            return Ok(State::Blocked);
        }
        if e.source.is_none() {
            note(d, "source_left_project");
            return Ok(State::Completed);
        }
        // Cloud operations require the bounded diagnostic composition.
        if (pipeline.cloud_index.is_none()
            || !crate::graph_v2::classification::app_diagnostic_routing(&pipeline.semantic.version))
            && [pipeline.one.descriptor(), pipeline.two.descriptor()]
                .into_iter()
                .chain(pipeline.verifier.map(|v| v.descriptor()))
                .any(|d| d.mode != ExecutionMode::Local)
        {
            note(d, "paid_execution_disabled");
            return Ok(State::Blocked);
        }
        let (stamp, extraction) = {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            source(&c, &e.project, &e.object)?.ok_or(Failure::Stale)?
        };
        let old = lease.previous.as_ref().and_then(|p| p.complete.as_ref());
        d.alignment = align(old, extraction.as_ref());
        let extractor_changed = if let Some(extractor) = pipeline.extractor {
            self.current_graph_claims(&e.project, &e.object)
                .map_err(|_| Error::Domain(Failure::Unavailable))?
                .is_some_and(|projection| {
                    projection.extraction.status != ExtractionStatus::Complete
                        || !extractor.accepts_complete_projection(&projection.extractor)
                })
        } else {
            false
        };
        if extractor_changed || d.alignment.iter().any(|a| a.change == Change::Incomplete) {
            note(d, "claims_incomplete");
            if let Some(extractor) = pipeline.extractor {
                stage(
                    if extractor.version() == crate::graph_v2::segments::SEGMENTS_VERSION {
                        "segmenting"
                    } else {
                        "extracting"
                    },
                );
                // Publication advances the clock; the next job freezes it.
                // The app's cloud adapter budgets up to 45 seconds each for
                // token counting and generation.
                let timeout = if pipeline.cloud_index.is_some() {
                    95
                } else {
                    30
                };
                // The provider slot is taken before the deadline starts.
                let _permit = match schedule.extraction_provider {
                    Some(provider) => Some(limiter.acquire(provider).await),
                    None => None,
                };
                match tokio::time::timeout(
                    std::time::Duration::from_secs(timeout),
                    self.project_graph_claims(&e.project, &e.object, extractor),
                )
                .await
                {
                    Ok(Ok(_)) => note(d, "claim_projection_published"),
                    Ok(Err(ProjectionError::Provider(ExtractionFailure::Provider(reason)))) => {
                        note(d, &format!("claim_extraction_provider_{reason:?}"));
                        if reason == Failure::Truncated
                            && extractor.version() == crate::providers::graph_app::MUSE_EXTRACTOR
                        {
                            return Ok(State::Blocked);
                        }
                    }
                    Ok(Err(ProjectionError::Provider(
                        ExtractionFailure::AttemptAlreadyRecorded,
                    ))) => {
                        note(d, "claim_extraction_attempt_already_recorded");
                        return Ok(State::Blocked);
                    }
                    Ok(Err(ProjectionError::Provider(ExtractionFailure::MalformedOutput))) => {
                        note(d, "claim_extraction_malformed_output");
                    }
                    Ok(Err(_)) => note(d, "claim_extraction_unavailable"),
                    Err(_) => note(d, "claim_extraction_timeout"),
                }
            }

            return Ok(State::Deferred);
        }
        if e.source
            .as_ref()
            .is_none_or(|expected| fingerprint(expected) != fingerprint(&stamp))
        {
            return Err(Failure::Stale.into());
        }
        if plan.is_none() {
            if let Some(provider) = pipeline.embedding.filter(|p| {
                p.identity().mode == ExecutionMode::Local || pipeline.cloud_index.is_some()
            }) {
                stage("embedding");
                let local_budget = IndexBudget {
                    max_objects: 1,
                    max_requests: 4,
                    max_input_tokens: 100_000,
                    max_cost_microusd: None,
                    rate: None,
                };
                let _permit = match schedule.embedding_provider {
                    Some(provider) => Some(limiter.acquire(provider).await),
                    None => None,
                };
                let indexed = self
                    .reconcile_graph_object(
                        &e.project,
                        &e.object,
                        provider,
                        pipeline.cloud_index.as_ref().unwrap_or(&local_budget),
                        stop,
                    )
                    .await;
                drop(_permit);
                match indexed {
                    Ok(report) => {
                        let overrun = pipeline.cloud_index.as_ref().is_some_and(|budget| {
                            report.estimated_tokens > budget.max_input_tokens
                                || report
                                    .cost_microusd
                                    .zip(budget.max_cost_microusd)
                                    .is_some_and(|(cost, cap)| cost > cap)
                        });
                        d.index = serde_json::to_value(&report).ok();
                        if overrun {
                            note(d, "embedding_accounting_overrun");
                            return Ok(State::Blocked);
                        }
                        if pipeline.cloud_index.is_some() {
                            if report.partial || !report.failures.is_empty() {
                                note(d, "embedding_incomplete");
                                return Ok(State::Deferred);
                            }
                            if report.requests > 0 {
                                // Yield after preparation. Queue ordering indexes the remaining
                                // sources before any candidate plan is frozen.
                                note(d, "claim_index_prepared");
                                return Ok(State::Pending);
                            }
                        }
                    }
                    Err(_) => {
                        note(d, "embedding_unavailable");
                        if pipeline.cloud_index.is_some() {
                            return Ok(State::Deferred);
                        }
                    }
                }
            }
            stage("discovering");
            // Planning reads and claims pair ownership across jobs. Hold the
            // project plan lock from discovery through checkpoint (no awaits).
            let _plan_guard = schedule.plan_lock.lock().await;
            let mut discovery = match self.discover_graph_candidates(
                &e.project,
                &e.object,
                pipeline.retrieval,
                stop,
            ) {
                Ok(discovery) => discovery,
                Err(_) if stop.load(Ordering::Relaxed) => return Ok(State::Cancelled),
                Err(_) => {
                    note(d, "discovery_unavailable");
                    return Ok(State::Deferred);
                }
            };
            if schedule.pipelining() {
                // Plan only against partners that are already fully indexed.
                // Their clocks are then stable, and a partner indexed later is
                // recovered by the quiescent discovery-frontier delta instead of
                // staling this plan mid-flight.
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                let mut ready = BTreeMap::new();
                let before = discovery.candidates.len();
                discovery.candidates.retain(|candidate| {
                    let other = candidate.pair.other.object.clone();
                    *ready.entry(other.clone()).or_insert_with(|| {
                        super::graph_v2_index::object_indexed(&c, &e.project, &other)
                            .unwrap_or(false)
                    })
                });
                if discovery.candidates.len() < before {
                    note(d, "partner_awaiting_index");
                }
            }
            if discovery.candidates.len() > MAX_CANDIDATES {
                discovery.candidates.truncate(MAX_CANDIDATES);
                discovery.partial_budget = true;
            }
            self.add_impact_candidates(lease, &mut discovery, &impacts)?;
            let coverage = Coverage {
                partial_budget: discovery.partial_budget || overflow,
                partial_claims: discovery.partial_claims,
                missing_vectors: discovery.missing_vectors,
                graph_truncated: discovery.graph_truncated,
                object_only_pairs: self.unresolved_object_only(lease, &discovery)?,
            };
            if overflow {
                note(d, "impact_revalidation_limit");
            }
            let clocks = {
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                let mut clocks = BTreeMap::new();
                // CGv2.5 reasoner mode fences only the focus and project epoch.
                // Partner currency is enforced where it matters: every reasoner
                // publication re-checks both endpoint revisions in its own
                // transaction, and partner edits re-discover through scoped
                // deltas. Partner generation clocks here caused a stale cascade
                // (a stale job bumps its own generation, staling every plan
                // that lists it as a partner).
                let partners: &[_] = if schedule.reasoner.is_some() {
                    &[]
                } else {
                    &discovery.candidates
                };
                for candidate in partners {
                    for object in [&candidate.pair.focus.object, &candidate.pair.other.object] {
                        clocks.insert(
                            object.clone(),
                            clock(&c, &e.project, object)?.ok_or(Failure::Stale)?,
                        );
                    }
                }
                if !fenced(&c, lease, &clocks)? {
                    return Err(Failure::Stale.into());
                }
                clocks
            };
            // Preserve historical human intent across changed claim IDs. Until
            // alignment is reviewed, protect the whole affected object pair.
            let protected: BTreeSet<_> = impacts
                .iter()
                .filter(|edge| {
                    edge.origin == Origin::User
                        && edge.status == Status::ReviewRequired
                        && edge.reason == Reason::Stale
                })
                .map(|edge| {
                    let (a, b) = edge.endpoints();
                    if a == e.object {
                        b
                    } else {
                        a
                    }
                })
                .collect();
            discovery.candidates.retain(|candidate| {
                let keep = !protected.contains(candidate.pair.other.object.as_str());
                if !keep {
                    d.review_required += 1;
                }
                keep
            });
            if d.review_required > 0 {
                note(d, "human_relation_needs_review");
            }
            {
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                let mut cached = BTreeMap::new();
                for edge in &impacts {
                    let input = &edge.observation.input;
                    let eligible = edge.trusted_verified()
                        || (edge.status == Status::Rejected && edge.origin == Origin::User);
                    if eligible && current(&c, input).is_ok() {
                        let mut ends = [input.a.claim.id.0.clone(), input.b.claim.id.0.clone()];
                        ends.sort();
                        cached.insert(ends, edge.status);
                    }
                }
                discovery.candidates.retain(|candidate| {
                    let (Some(a), Some(b)) =
                        (&candidate.pair.focus.claim, &candidate.pair.other.claim)
                    else {
                        return true;
                    };
                    let mut ends = [a.clone(), b.clone()];
                    ends.sort();
                    match cached.get(&ends) {
                        Some(Status::Verified) => {
                            d.provider_pairs_cached += 1;
                            false
                        }
                        Some(Status::Rejected) => {
                            d.human_rejections_cached += 1;
                            false
                        }
                        _ => true,
                    }
                });
            }
            let mut inputs = self.classification_inputs(&discovery, &pipeline.semantic.version)?;
            for input in &mut inputs {
                input.coverage = coverage.clone();
            }
            let mut policy = pipeline.semantic.clone();
            policy.max_requests = policy.max_requests.min(64);
            policy.max_tokens = policy.max_tokens.min(1_000_000);
            policy.max_cost_microusd = policy.max_cost_microusd.min(100_000);
            let mut shared = Vec::new();
            {
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                let mut sorted = Vec::with_capacity(inputs.len());
                for input in inputs {
                    let existing:Option<(String,String,String,String)>=c.query_row(
                        "SELECT o.payload,r.manifest,p.run_id,p.candidate_id FROM cg2_evolution_pairs p
                         JOIN cg2_semantic_observations o ON o.run_id=p.run_id AND o.candidate_id=p.candidate_id
                         JOIN cg2_semantic_runs r ON r.id=p.run_id WHERE p.id=?1",
                        [pair_key(&input)],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
                    if let Some((raw, config, run, candidate)) = existing {
                        let previous: Observation = decode(&raw)?;
                        let config: super::graph_v2_classification::Manifest = decode(&config)?;
                        let negative = previous.effective.as_ref().is_some_and(|answer| {
                            answer.judgement.verdict
                                == crate::graph_v2::decision::Verdict::Classified(
                                    crate::graph_v2::ontology::Label::NO_RELATION,
                                )
                        });
                        let compatible = fingerprint(&policy) == fingerprint(&config.policy)
                            && pipeline.one.descriptor() == &config.one
                            && pipeline.two.descriptor() == &config.two;
                        // A resolved negative belongs to its original policy
                        // and permission generation. An unresolved attempt
                        // remains with its original owner.
                        let resolved_negative = negative
                            && previous.failure.is_none()
                            && current(&c, &previous.input).is_ok();
                        if resolved_negative {
                            let permitted =
                                super::graph_v2_classification::observation_permissions(
                                    &c, &run, &config, &previous,
                                )?;
                            if compatible && permitted {
                                d.negative_cached += 1;
                            } else {
                                sorted.push(input);
                            }
                        } else if compatible {
                            shared.push(SharedPair { run, candidate });
                        } else {
                            d.shared_deferred += 1;
                        }
                    } else {
                        sorted.push(input);
                    }
                }
                inputs = sorted;
            }
            let run = if inputs.is_empty() {
                None
            } else {
                Some(self.begin_semantic_run(
                    &lease.id,
                    &e.project,
                    &inputs,
                    coverage.clone(),
                    &policy,
                    pipeline.one.descriptor(),
                    pipeline.two.descriptor(),
                )?)
            };
            // CGv2.5 Phase 1a: record this source's relevance floor and partner
            // revisions, so later changes can re-discover only affected sources.
            let mut scoped_diagnostics = discovery.diagnostics.clone();
            if schedule.scoped_discovery {
                let partners: BTreeMap<String, String> = discovery
                    .candidates
                    .iter()
                    .map(|c| (c.pair.other.object.clone(), c.pair.other.revision.clone()))
                    .collect();
                let record = {
                    let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                    super::graph_v25_scoped::plan_record(
                        &c,
                        &e.project,
                        &e.object,
                        &partners,
                        discovery.partial_budget,
                    )?
                };
                if let Some(map) = scoped_diagnostics.as_object_mut() {
                    map.insert(
                        "scoped".into(),
                        serde_json::to_value(&record).unwrap_or_default(),
                    );
                }
            }
            let created = Plan {
                discovery: Some(scoped_diagnostics),
                run,
                clocks,
                coverage,
                affected: impacts.iter().map(|r| r.id.clone()).collect(),
                alignment: d.alignment.clone(),
                more_impact: overflow,
                review_required: d.review_required,
                cached: d.provider_pairs_cached,
                rejections_cached: d.human_rejections_cached,
                shared_deferred: d.shared_deferred,
                shared,
                negative_cached: d.negative_cached,
            };
            if !self.checkpoint_evolution(lease, &created, &inputs)? {
                return Err(Failure::Stale.into());
            }
            *plan = Some(created);
            if schedule.scoped_discovery {
                let report = self.enqueue_scoped_deltas(&e.project, &e.object)?;
                note(d, &format!("scoped_examined:{}", report.examined));
                note(
                    d,
                    &format!("scoped_queued:{}", report.queued + report.already_pending),
                );
                if report.overflow > 0 {
                    note(d, "scoped_reconciliation_requested");
                }
            }
        }
        let plan = plan.as_ref().expect("persisted plan");
        d.review_required = plan.review_required;
        d.provider_pairs_cached = plan.cached;
        d.human_rejections_cached = plan.rejections_cached;
        d.shared_deferred = plan.shared_deferred;
        d.negative_cached = plan.negative_cached;
        if d.shared_deferred > 0 {
            note(d, "shared_pair_pending_or_requires_review");
        }
        d.retained = plan.cached;
        d.alignment = plan.alignment.clone();
        d.coverage = Some(plan.coverage.clone());
        d.discovery = plan.discovery.clone();
        // In reasoner mode a candidate cap is a deterministic bound, not a
        // retryable gap: retrying replans the same capped set. It stays noted
        // (`candidate_coverage_bounded`); scoped reconciliation covers partners
        // that become relevant later.
        let coverage_incomplete = if schedule.reasoner.is_some() {
            let mut coverage = plan.coverage.clone();
            coverage.partial_budget = false;
            coverage.incomplete()
        } else {
            plan.coverage.incomplete()
        };
        let mut partial = coverage_incomplete
            || plan.more_impact
            || d.review_required > 0
            || d.shared_deferred > 0;
        if plan.coverage.missing_vectors > 0 {
            note(d, "semantic_retrieval_incomplete");
        }
        if plan.coverage.partial_claims {
            note(d, "discovery_claims_incomplete");
        }
        if plan.coverage.partial_budget {
            note(d, "candidate_coverage_bounded");
        }
        let fence = |c: &Connection| fenced(c, lease, &plan.clocks);
        {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            if !fence(&c)? {
                return Err(Failure::Stale.into());
            }
        }
        // CGv2.5 reasoner mode: shared claim pairs belong to the owning run;
        // idea-pair ownership decides who reasons about them. Legacy P4
        // verification of shared pairs never runs here.
        let shared: &[_] = if schedule.reasoner.is_some() {
            &[]
        } else {
            &plan.shared
        };
        for item in shared {
            if stop.load(Ordering::Relaxed) {
                return Ok(State::Cancelled);
            }
            // Only the owning job resolves a shared pair. While that owner is
            // still running, wait instead of verifying the same candidate twice.
            // Owners always planned earlier, so waits cannot form a cycle.
            let waited = tokio::time::Instant::now();
            while self.pair_owner_running(&item.run, &item.candidate)?
                && waited.elapsed() < schedule.shared_wait
            {
                if stop.load(Ordering::Relaxed) {
                    return Ok(State::Cancelled);
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            let persisted = {
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                super::graph_v2_classification::observation(&c, &item.run, &item.candidate)?
            };
            // A shared pair can use already published classification. Only its
            // owner can retry classification or resolve a pending request.
            if persisted.effective.is_none() || persisted.failure.is_some() {
                d.shared_deferred += 1;
                note(d, "shared_pair_pending_or_requires_review");
                partial = true;
                continue;
            }
            if let Some(outcome) =
                self.retained_evolution_assessment(&item.run, &item.candidate, &fence)?
            {
                partial |= {
                    let _guard = schedule.plan_lock.lock().await;
                    self.record_outcome(lease, plan, &impacts, outcome, d)?
                };
                continue;
            }
            stage("verifying");
            let outcome = self
                .verify_evolution_relation(
                    &item.run,
                    &item.candidate,
                    pipeline.verifier,
                    stop,
                    &fence,
                    pipeline.cloud_index.is_some(),
                )
                .await?;
            stage("updating");
            partial |= {
                let _guard = schedule.plan_lock.lock().await;
                self.record_outcome(lease, plan, &impacts, outcome, d)?
            };
        }
        d.classification_run = plan.run.clone();
        if let Some(reasoner) = schedule.reasoner.as_deref() {
            return self
                .reason_escalated(
                    lease,
                    plan.run.as_deref(),
                    &plan.shared,
                    pipeline,
                    schedule,
                    reasoner,
                    stop,
                    limiter,
                    d,
                    partial,
                    &stage,
                )
                .await;
        }
        let Some(run) = &plan.run else {
            return Ok(if partial {
                State::Partial
            } else {
                State::Completed
            });
        };
        stage("classifying");
        // Progressive publication: verification of a settled positive starts
        // while the rest of the run is still classifying. Outcomes are recorded
        // afterwards in the original deterministic candidate order.
        let classified_done = AtomicBool::new(false);
        let diagnostic = pipeline.cloud_index.is_some();
        let classify = async {
            let report = if schedule.streaming {
                crate::graph_v2_classification_runtime::execute_streaming(
                    self,
                    run,
                    pipeline.one,
                    pipeline.two,
                    stop,
                    limiter,
                )
                .await
            } else {
                crate::graph_v2_classification_runtime::execute_with(
                    self,
                    run,
                    pipeline.one,
                    pipeline.two,
                    stop,
                    limiter,
                )
                .await
            };
            classified_done.store(true, Ordering::SeqCst);
            report
        };
        let stream = self.stream_verification(
            run,
            pipeline.verifier,
            stop,
            &fence,
            diagnostic,
            limiter,
            &classified_done,
        );
        let (classified, streamed) = crate::graph_v2_concurrency::join2(classify, stream).await;
        let classified = classified?;
        let mut streamed = streamed?;
        partial |= classified.partial;
        d.negative_audit = serde_json::to_value(audit_metrics(&classified.observations)).ok();
        for observation in classified.observations {
            if stop.load(Ordering::Relaxed) {
                note(d, "cancelled");
                return Ok(State::Cancelled);
            }
            if let Some(failure) = observation.failure {
                note(d, &format!("classification_{failure:?}"));
            }
            if observation.effective.is_none() {
                d.deferred += 1;
                note(d, "classification_unresolved");
                partial = true;
                continue;
            }
            stage("verifying");
            let outcome = match streamed.remove(&observation.input.pair.id) {
                Some(outcome) => outcome?,
                None => {
                    self.verify_evolution_relation(
                        run,
                        &observation.input.pair.id,
                        pipeline.verifier,
                        stop,
                        &fence,
                        diagnostic,
                    )
                    .await?
                }
            };
            partial |= outcome.partial;
            stage("updating");
            partial |= {
                let _guard = schedule.plan_lock.lock().await;
                self.record_outcome(lease, plan, &impacts, outcome, d)?
            };
        }
        // Taken after every verification: a source, permission or attempt change
        // during verification still marks the job partial (once per job).
        let final_report = self.semantic_report(run)?;
        partial |= final_report.partial;
        d.stage_requests = final_report.requests;
        d.estimated_cost_microusd = final_report.budget_charged_microusd;
        Ok(if partial {
            State::Partial
        } else {
            State::Completed
        })
    }

    /// CGv2.5 Phase 1c: Drex S1 only, then the unified reasoner for every
    /// idea pair with at least one claim pair that the gate did not close.
    #[allow(clippy::too_many_arguments)]
    async fn reason_escalated(
        &self,
        lease: &Lease,
        run: Option<&str>,
        shared: &[SharedPair],
        pipeline: &Pipeline<'_>,
        schedule: &Schedule,
        reasoner: &dyn crate::graph_v2::reasoner::Reasoner,
        stop: &AtomicBool,
        limiter: &ProviderLimiter,
        d: &mut Diagnostic,
        mut partial: bool,
        stage: &(dyn Fn(&'static str) + Sync),
    ) -> Result<State> {
        use crate::graph_v2::classification::Stage;
        use crate::graph_v2::decision::Verdict;
        use crate::graph_v2::ontology::{Direction, Label};
        use crate::graph_v2::reasoner::{DrexVote, Endpoint as ReasonerEndpoint, Hint};
        let e = &lease.event;
        // Relations bound to a superseded revision are moved to stale first.
        let staled = self.stale_cg25_relations(&e.project)?;
        if staled > 0 {
            note(d, &format!("cg25_relations_staled:{staled}"));
        }
        let mut observations = Vec::new();
        if let Some(run) = run {
            stage("classifying");
            let classified = crate::graph_v2_classification_runtime::execute_stages_with(
                self,
                run,
                pipeline.one,
                pipeline.two,
                stop,
                &[Stage::One],
                limiter,
            )
            .await?;
            // Only an S1 gap or accounting failure leaves classification work behind.
            partial |= classified.observations.iter().any(|o| o.one.is_none())
                || classified
                    .accounting
                    .iter()
                    .any(|a| a.failure == Some(Failure::CostOverrun));
            d.negative_audit = serde_json::to_value(audit_metrics(&classified.observations)).ok();
            observations = classified.observations;
        }
        let segment_of = |side: &crate::graph_v2::classification::ClaimSource| {
            side.extraction
                .claims
                .iter()
                .filter(|c| {
                    c.anchors
                        .first()
                        .is_some_and(|a| a.field == crate::graph_v2::claims::Field::Body)
                })
                .position(|c| c.id == side.claim.id)
        };
        // D7: claim pairs this source already classified in an earlier run
        // (for example before a cancellation re-plan) arrive as shared pairs.
        // Their persisted S1 observations are escalated like this run's own;
        // idea-pair ownership prevents a second reasoner dispatch.
        {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            for item in shared {
                let o =
                    super::graph_v2_classification::observation(&c, &item.run, &item.candidate)?;
                if run.is_none() {
                    // Cached-only jobs may repair a rejected idea pair using
                    // settled S1 evidence. Leave other shared work with its owner.
                    if o.one.is_none() {
                        continue;
                    }
                    let endpoint =
                        |side: &crate::graph_v2::classification::ClaimSource| ReasonerEndpoint {
                            object: side.snapshot.key.object.0.clone(),
                            revision: side.snapshot.key.revision.0.clone(),
                        };
                    let (a, b) = (endpoint(&o.input.a), endpoint(&o.input.b));
                    if super::graph_v25_reasoner::retry_feedback(&c, &e.project, &a, &b)?.is_empty()
                        && !super::graph_v25_reasoner::judged_by_retired_version(
                            &c, &e.project, &a, &b,
                        )?
                    {
                        continue;
                    }
                } else if o.one.is_none() {
                    // The owner run has not classified it yet: retry later.
                    partial = true;
                    note(d, "cg25_shared_pair_pending");
                    continue;
                }
                observations.push(o);
            }
        }
        let mut partners: BTreeMap<String, Vec<Hint>> = BTreeMap::new();
        let mut closed = 0usize;
        for o in &observations {
            let Some(one) = &o.one else {
                if let Some(failure) = o.failure {
                    note(d, &format!("classification_{:?}", failure));
                    partial = true;
                }
                continue;
            };
            let negative = matches!(
                o.effective.as_ref().map(|s| &s.judgement.verdict),
                Some(Verdict::Classified(Label::NoRelation { .. }))
            );
            if negative {
                closed += 1;
                continue;
            }
            let a_is_focus = o.input.a.snapshot.key.object.0 == e.object;
            let (f, p) = if a_is_focus {
                (&o.input.a, &o.input.b)
            } else {
                (&o.input.b, &o.input.a)
            };
            let (Some(fs), Some(ps)) = (segment_of(f), segment_of(p)) else {
                partial = true;
                continue;
            };
            let drex = match &one.judgement.verdict {
                Verdict::Classified(Label::Relation { kind, direction }) => Some(DrexVote {
                    kind: Some(*kind),
                    focus_is_source: match direction {
                        Direction::Symmetric => None,
                        Direction::AToB => Some(a_is_focus),
                        Direction::BToA => Some(!a_is_focus),
                    },
                }),
                Verdict::Classified(Label::NoRelation { .. }) => Some(DrexVote {
                    kind: None,
                    focus_is_source: None,
                }),
                _ => None,
            };
            partners
                .entry(p.snapshot.key.object.0.clone())
                .or_default()
                .push(Hint {
                    focus_segment: fs,
                    partner_segment: ps,
                    drex,
                });
        }
        note(d, &format!("cg25_gate_closed:{closed}"));
        note(d, &format!("cg25_escalated_idea_pairs:{}", partners.len()));
        if partners.is_empty() {
            return Ok(if partial {
                State::Partial
            } else {
                State::Completed
            });
        }
        stage("reasoning");
        let report = self
            .reason_about_partners_batched(
                &e.project,
                &lease.id,
                &e.object,
                &partners,
                reasoner,
                schedule.verifier.as_deref(),
                stop,
                limiter,
                schedule.reasoner_batch,
            )
            .await?;
        note(d, &format!("cg25_reasoner_requests:{}", report.requests));
        note(d, &format!("cg25_published:{}", report.published));
        if report.owned_elsewhere > 0 {
            note(
                d,
                &format!("cg25_pairs_owned_elsewhere:{}", report.owned_elsewhere),
            );
        }
        if report.uncertain > 0 {
            note(d, "cg25_reasoner_unknown_attempt");
        }
        d.verified += report.by_tier.get("agreed").copied().unwrap_or(0)
            + report.by_tier.get("confirmed").copied().unwrap_or(0);
        d.review_required += report.by_tier.get("possible").copied().unwrap_or(0);
        d.no_relation += report.unrelated + closed;
        if report.cancelled || stop.load(Ordering::Relaxed) {
            return Ok(State::Cancelled);
        }
        partial |= report.partial();
        Ok(if partial {
            State::Partial
        } else {
            State::Completed
        })
    }

    /// Verify settled positives concurrently while classification continues.
    /// Each verification persists through the normal fenced verification path,
    /// so a published proposal is visible to the GUI as soon as it settles.
    #[allow(clippy::too_many_arguments)]
    async fn stream_verification(
        &self,
        run: &str,
        verifier: Option<&dyn Verifier>,
        stop: &AtomicBool,
        fence: &(dyn Fn(&Connection) -> Result<bool> + Sync),
        diagnostic: bool,
        limiter: &ProviderLimiter,
        classified_done: &AtomicBool,
    ) -> Result<BTreeMap<String, Result<super::graph_v2_verification::Outcome>>> {
        let provider = verifier
            .map(|v| v.descriptor().provider.clone())
            .unwrap_or_default();
        let ceiling = limiter.limit(&provider).max(1);
        let mut started = BTreeSet::new();
        let mut outcomes = BTreeMap::new();
        let mut tasks = crate::graph_v2_concurrency::TaskSet::default();
        loop {
            // Read the flag before scanning so a final scan always follows it.
            let done = classified_done.load(Ordering::SeqCst);
            if !stop.load(Ordering::Relaxed) && tasks.len() < ceiling {
                for candidate in self.settled_positive_candidates(run)? {
                    if tasks.len() >= ceiling {
                        break;
                    }
                    if !started.insert(candidate.clone()) {
                        continue;
                    }
                    let provider = provider.as_str();
                    tasks.push(async move {
                        let _permit = limiter.acquire(provider).await;
                        let outcome = self
                            .verify_evolution_relation(
                                run, &candidate, verifier, stop, fence, diagnostic,
                            )
                            .await;
                        (candidate, outcome)
                    });
                }
            }
            if tasks.is_empty() {
                if done || stop.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                continue;
            }
            if let Ok(Some((candidate, outcome))) =
                tokio::time::timeout(std::time::Duration::from_millis(100), tasks.next()).await
            {
                outcomes.insert(candidate, outcome);
            }
        }
        Ok(outcomes)
    }

    fn record_outcome(
        &self,
        lease: &Lease,
        plan: &Plan,
        impacts: &[Edge],
        outcome: super::graph_v2_verification::Outcome,
        d: &mut Diagnostic,
    ) -> Result<bool> {
        let mut partial = false;
        match (outcome.status, outcome.reason) {
            (_, Reason::NoRelation) => d.no_relation += 1,
            (Status::Verified, _) => {
                d.verified += 1;
                if let Some(new) = outcome.edge {
                    if impacts.iter().any(|old| old.id == new.id) {
                        d.retained += 1;
                    }
                    for old in impacts {
                        if self.supersede_revalidated(lease, plan, old, &new)? {
                            d.superseded += 1;
                        }
                    }
                }
            }
            (Status::Rejected, _) => d.rejected += 1,
            (Status::ReviewRequired | Status::Suggested, _) => {
                d.review_required += 1;
                partial = true;
            }
            (Status::Stale, _) => return Err(Failure::Stale.into()),
            _ => {
                d.deferred += 1;
                note(d, &format!("verification_{:?}", outcome.reason));
                partial = true;
            }
        }
        Ok(partial)
    }
}

#[cfg(test)]
#[path = "graph_v2_evolution_tests.rs"]
mod tests;
