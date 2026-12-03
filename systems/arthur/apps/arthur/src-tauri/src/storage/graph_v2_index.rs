//! Device-local index on the existing journal-owned connection.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::graph_v2::claims::ExtractionStatus;
use crate::graph_v2::embedding::{decode, digest, normalize, space, Failure, Provider};
use crate::graph_v2::project::{ExecutionMode, ProjectEmbedding};
use crate::graph_v2::retrieval::{self, Discovery, Document, Endpoint, Policy};

use super::capture_store::{CaptureStore, StoreError};
use super::graph_v2_claims::{current_source, projection_in, ProjectionError};
use super::graph_v2_store::embedding_in;
use super::journal::JournaledError;
use super::project_store::{open_project_in, ProjectError};

#[derive(Debug)]
pub(crate) enum IndexError {
    Failure(Failure),
    Project(ProjectError),
    Projection(ProjectionError),
    Storage(StoreError),
}

impl From<StoreError> for IndexError {
    fn from(error: StoreError) -> Self {
        Self::Storage(error)
    }
}
impl From<rusqlite::Error> for IndexError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.into())
    }
}
impl From<ProjectError> for IndexError {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}
impl From<ProjectionError> for IndexError {
    fn from(error: ProjectionError) -> Self {
        Self::Projection(error)
    }
}
impl From<Failure> for IndexError {
    fn from(error: Failure) -> Self {
        Self::Failure(error)
    }
}

type Result<T> = std::result::Result<T, IndexError>;

#[derive(Clone)]
struct Scope {
    config: ProjectEmbedding,
    updated: String,
    space: String,
}

impl Scope {
    fn open(connection: &Connection, project: &str) -> Result<Self> {
        let row = open_project_in(connection, project)?;
        let config = embedding_in(connection, project)?.ok_or(ProjectError::GraphPaused)?;
        Ok(Self {
            updated: row.updated_at,
            space: space(&config.identity),
            config,
        })
    }

    fn permits(&self) -> Result<()> {
        if self.config.identity.input_template != "cg2.embedding.1" {
            return Err(Failure::WrongSpace.into());
        }
        if self.config.identity.mode == ExecutionMode::Cloud && !self.config.cloud_consent {
            return Err(Failure::ConsentDenied.into());
        }
        Ok(())
    }

    fn same(&self, expected: &Self) -> bool {
        self.space == expected.space
            && self.updated == expected.updated
            && self.config.generation == expected.config.generation
    }
}

struct Source {
    revision: String,
    generation: i64,
    projection: Option<String>,
    claims_complete: bool,
    documents: Vec<(Endpoint, String)>,
}

const MAX_CLAIMS_PER_OBJECT: usize = 256;

fn source(connection: &Connection, project: &str, object: &str) -> Result<Source> {
    let generation = connection.query_row(
        "SELECT COALESCE(g.generation,0) FROM knowledge_objects o
         LEFT JOIN cg2_membership_generation g ON g.object_id=o.id WHERE o.id=?1 AND o.project_id=?2",
        params![object, project], |row| row.get::<_, i64>(0),
    ).optional()?.ok_or(Failure::Stale)?;
    let source = current_source(connection, project, object)?;
    let snapshot = source.snapshot();
    let revision = snapshot.key.revision.0.clone();
    let endpoint = Endpoint {
        object: object.into(),
        revision: revision.clone(),
        claim: None,
    };
    let mut documents = vec![(endpoint, format!("{}\n{}", snapshot.title, snapshot.body))];
    let bounded: bool = connection.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM cg2_claim_projections WHERE project_id=?1 AND object_id=?2
          AND revision_id=?3 AND length(CAST(payload AS BLOB))>2097152)",
        params![project, object, revision],
        |row| row.get(0),
    )?;
    let projection = match if bounded {
        projection_in(connection, &source)
    } else {
        Ok(None)
    } {
        Ok(projection) => projection,
        Err(ProjectionError::Invalid(_)) => None,
        Err(error) => return Err(error.into()),
    };
    let fingerprint = projection.as_ref().map(|projection| {
        // Partial results can change even when extractor version and source do not.
        digest(
            &serde_json::to_vec(&projection.extraction).expect("typed extraction is serializable"),
        )
    });
    let mut claims_complete = false;
    if let Some(projection) = projection {
        claims_complete = projection.extraction.status == ExtractionStatus::Complete
            && projection.extraction.claims.len() <= MAX_CLAIMS_PER_OBJECT;
        for claim in projection
            .extraction
            .claims
            .into_iter()
            .take(MAX_CLAIMS_PER_OBJECT)
        {
            let mut text = claim.statement.clone();
            let mut quotes = BTreeSet::new();
            for span in claim
                .anchors
                .iter()
                .chain(&claim.context)
                .chain(claim.qualifiers())
            {
                if !claim.statement.contains(&span.quote) && quotes.insert(&span.quote) {
                    text.push('\n');
                    text.push_str(&span.quote);
                }
            }
            documents.push((
                Endpoint {
                    object: object.into(),
                    revision: revision.clone(),
                    claim: Some(claim.id.0),
                },
                text,
            ));
        }
    }
    Ok(Source {
        revision,
        generation,
        projection: fingerprint,
        claims_complete,
        documents,
    })
}

impl Source {
    fn same(&self, expected: &Self) -> bool {
        self.revision == expected.revision
            && self.generation == expected.generation
            && self.projection == expected.projection
            && self.claims_complete == expected.claims_complete
    }
}

struct Stored {
    revision: String,
    generation: i64,
    space: String,
    hash: String,
    template: String,
    dimensions: usize,
    bytes: Option<Vec<u8>>,
}

fn vector(
    connection: &Connection,
    project: &str,
    scope: &Scope,
    item: &Endpoint,
    generation: i64,
    text: &str,
    exact_revision: bool,
) -> Result<Option<Vec<f32>>> {
    let stored = connection.query_row(
        "SELECT revision_id,generation,space,input_hash,template,dimensions,vector FROM cg2_embeddings
         WHERE project_id=?1 AND object_id=?2 AND claim_id=?3",
        params![project,item.object,item.claim.as_deref().unwrap_or("")],
        |row| Ok(Stored { revision:row.get(0)?,generation:row.get(1)?,space:row.get(2)?,hash:row.get(3)?,
            template:row.get(4)?,dimensions:row.get::<_,u32>(5)? as usize,bytes:row.get(6)? }),
    ).optional()?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    if (exact_revision && stored.revision != item.revision)
        || stored.generation != generation
        || stored.space != scope.space
        || stored.template != scope.config.identity.input_template
        || stored.dimensions != scope.config.identity.dimensions as usize
        || stored.hash != digest(text.as_bytes())
    {
        return Ok(None);
    }
    Ok(stored
        .bytes
        .as_deref()
        .and_then(|bytes| decode(bytes, stored.dimensions).ok()))
}

/// CGv2.5 Phase 1b: segment identity is revision-bound, so an edit gives
/// unchanged sentences new claim IDs. Their embedding input is
/// byte-identical, so a vector stored for the same object, embedding space,
/// template, dimensions and input hash is reused instead of re-embedded.
fn same_text(
    connection: &Connection,
    project: &str,
    scope: &Scope,
    item: &Endpoint,
    generation: i64,
    text: &str,
) -> Result<Option<Vec<f32>>> {
    if item.claim.is_none() {
        return Ok(None);
    }
    let dimensions = scope.config.identity.dimensions as usize;
    let bytes: Option<Vec<u8>> = connection
        .query_row(
            "SELECT vector FROM cg2_embeddings WHERE project_id=?1 AND object_id=?2 AND claim_id<>''
              AND generation=?3 AND space=?4 AND template=?5 AND dimensions=?6 AND input_hash=?7
              AND vector IS NOT NULL LIMIT 1",
            params![project, item.object, generation, scope.space,
                scope.config.identity.input_template, dimensions as u32, digest(text.as_bytes())],
            |row| row.get(0),
        )
        .optional()?;
    Ok(bytes.and_then(|bytes| decode(&bytes, dimensions).ok()))
}

fn save(
    connection: &Connection,
    project: &str,
    scope: &Scope,
    generation: i64,
    endpoint: &Endpoint,
    text: &str,
    result: &std::result::Result<Vec<f32>, Failure>,
) -> Result<()> {
    let existing = vector(connection, project, scope, endpoint, generation, text, true)?;
    if existing.is_some() {
        return Ok(());
    }
    let bytes = result.as_ref().ok().map(|values| {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>()
    });
    let failure = result.as_ref().err().map(|code| code.code());
    connection.execute("INSERT INTO cg2_embeddings(project_id,object_id,claim_id,revision_id,generation,space,template,input_hash,dimensions,vector,failure)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
        ON CONFLICT(project_id,object_id,claim_id) DO UPDATE SET revision_id=excluded.revision_id,generation=excluded.generation,
         space=excluded.space,template=excluded.template,input_hash=excluded.input_hash,dimensions=excluded.dimensions,vector=excluded.vector,failure=excluded.failure",
        params![project,endpoint.object,endpoint.claim.as_deref().unwrap_or(""),endpoint.revision,generation,
            scope.space,scope.config.identity.input_template,digest(text.as_bytes()),scope.config.identity.dimensions,bytes,failure])?;
    Ok(())
}

/// Limits apply to one explicit reconciliation run. Billing rates are supplied
/// by its operator, in micro-USD per million input tokens.
#[derive(Clone, Copy)]
pub(crate) struct IndexBudget {
    pub max_objects: usize,
    pub max_requests: usize,
    pub max_input_tokens: u64,
    pub max_cost_microusd: Option<u64>,
    pub rate: Option<u64>,
}

#[derive(Default, Debug, Serialize)]
pub(crate) struct IndexReport {
    pub objects: usize,
    pub requests: usize,
    pub ready: usize,
    pub reused: usize,
    pub incomplete_claim_objects: usize,
    pub estimated_tokens: u64,
    pub reported_tokens: u64,
    pub unmetered_requests: usize,
    pub cost_microusd: Option<u64>,
    pub failures: BTreeMap<Failure, usize>,
    pub partial: bool,
    pub next_after: Option<String>,
}

fn price(tokens: u64, rate: u64) -> u64 {
    (u128::from(tokens) * u128::from(rate))
        .div_ceil(1_000_000)
        .min(u128::from(u64::MAX)) as u64
}

fn object_page(
    connection: &Connection,
    project: &str,
    after: &str,
    take: usize,
) -> Result<Vec<String>> {
    let mut query = connection.prepare(
        "SELECT id FROM knowledge_objects WHERE project_id=?1 AND id>?2 ORDER BY id LIMIT ?3",
    )?;
    let rows = query
        .query_map(params![project, after, take as i64], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn cancelled(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) {
        Err(Failure::Interrupted.into())
    } else {
        Ok(())
    }
}

/// Sources with queued work, complete claims and a missing or stale vector, in object order, at most
/// `limit`. Uses the same freshness checks as retrieval; row presence alone is insufficient.
///
/// The queue prefers these over discovery so a source never plans against partners that have not been
/// indexed yet. Returning every such source (not just the first) matters: when the first one is already
/// leased and being indexed, naming only it gives the other leases no preference, and sources that are
/// already indexed start discovery against a mostly unindexed project and exhaust their attempts.
pub(super) fn unindexed_sources(
    connection: &Connection,
    project: &str,
    limit: usize,
) -> Result<Vec<String>> {
    let scope = Scope::open(connection, project)?;
    let mut query = connection.prepare(
        "SELECT s.object_id FROM cg2_evolution_sources s
        JOIN knowledge_objects o ON o.id=s.object_id AND o.project_id=s.project_id
        WHERE s.project_id=?1 AND s.generation>s.consumed ORDER BY s.object_id",
    )?;
    let objects = query.query_map([project], |row| row.get::<_, String>(0))?;
    let mut missing = Vec::new();
    for object in objects {
        if missing.len() >= limit {
            break;
        }
        let object = object?;
        let input = source(connection, project, &object)?;
        if !input.claims_complete {
            continue;
        }
        for (endpoint, text) in &input.documents {
            if vector(
                connection,
                project,
                &scope,
                endpoint,
                input.generation,
                text,
                true,
            )?
            .is_none()
            {
                missing.push(object);
                break;
            }
        }
    }
    Ok(missing)
}

/// Whether a source has complete current claims and a current vector for every
/// document. Only such partners are planned against by the Phase 0b pipeline,
/// so a partner that is indexed later cannot stale an existing plan; the
/// discovery frontier delta picks it up instead.
pub(super) fn object_indexed(connection: &Connection, project: &str, object: &str) -> Result<bool> {
    let scope = Scope::open(connection, project)?;
    let input = source(connection, project, object)?;
    if !input.claims_complete {
        return Ok(false);
    }
    for (endpoint, text) in &input.documents {
        if vector(
            connection,
            project,
            &scope,
            endpoint,
            input.generation,
            text,
            true,
        )?
        .is_none()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Every current vector of a source (object document plus each claim or
/// segment document). Missing or stale vectors are skipped.
pub(super) fn current_vectors(
    connection: &Connection,
    project: &str,
    object: &str,
) -> Result<Vec<Vec<f32>>> {
    let scope = Scope::open(connection, project)?;
    let input = source(connection, project, object)?;
    let mut vectors = Vec::new();
    for (endpoint, text) in &input.documents {
        if let Some(v) = vector(
            connection,
            project,
            &scope,
            endpoint,
            input.generation,
            text,
            true,
        )? {
            vectors.push(v);
        }
    }
    Ok(vectors)
}

/// The object-level (title + body) vector of the current revision, if indexed.
pub(super) fn object_vector(
    connection: &Connection,
    project: &str,
    object: &str,
) -> Result<Option<Vec<f32>>> {
    let scope = Scope::open(connection, project)?;
    let input = source(connection, project, object)?;
    match input.documents.first() {
        Some((endpoint, text)) => vector(
            connection,
            project,
            &scope,
            endpoint,
            input.generation,
            text,
            true,
        ),
        None => Ok(None),
    }
}

/// Current source text (title and body) for the lexical relevance check.
pub(super) fn current_text(connection: &Connection, project: &str, object: &str) -> Result<String> {
    let input = source(connection, project, object)?;
    Ok(input
        .documents
        .first()
        .map(|(_, text)| text.clone())
        .unwrap_or_default())
}

/// Highest cosine similarity between any pair of document vectors.
pub(crate) fn max_cosine(a: &[Vec<f32>], b: &[Vec<f32>]) -> f64 {
    let mut best = f64::MIN;
    for x in a {
        for y in b {
            if x.len() != y.len() || x.is_empty() {
                continue;
            }
            let (mut dot, mut nx, mut ny) = (0f64, 0f64, 0f64);
            for (p, q) in x.iter().zip(y) {
                dot += f64::from(*p) * f64::from(*q);
                nx += f64::from(*p) * f64::from(*p);
                ny += f64::from(*q) * f64::from(*q);
            }
            if nx > 0.0 && ny > 0.0 {
                best = best.max(dot / (nx.sqrt() * ny.sqrt()));
            }
        }
    }
    best
}

/// Lowercased content tokens (letters of any script, length >= 4), used as a
/// language-agnostic lexical relevance signal for scoped discovery.
pub(crate) fn content_tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 4)
        .map(|t| t.to_lowercase())
        .collect()
}

impl CaptureStore {
    /// The caller supplies a provider and an explicit run budget. P2 installs
    /// no scheduler. A restart can safely revisit the same page.
    pub(crate) async fn reconcile_graph_index(
        &self,
        project: &str,
        after: &str,
        provider: &dyn Provider,
        budget: &IndexBudget,
        stop: &AtomicBool,
    ) -> Result<IndexReport> {
        self.reconcile_graph_index_selection(project, after, None, provider, budget, stop)
            .await
    }

    pub(super) async fn reconcile_graph_object(
        &self,
        project: &str,
        object: &str,
        provider: &dyn Provider,
        budget: &IndexBudget,
        stop: &AtomicBool,
    ) -> Result<IndexReport> {
        self.reconcile_graph_index_selection(project, "", Some(object), provider, budget, stop)
            .await
    }

    async fn reconcile_graph_index_selection(
        &self,
        project: &str,
        after: &str,
        object: Option<&str>,
        provider: &dyn Provider,
        budget: &IndexBudget,
        stop: &AtomicBool,
    ) -> Result<IndexReport> {
        if !(1..=500).contains(&budget.max_objects) || budget.max_requests > 2048 {
            return Err(Failure::Budget.into());
        }
        let (scope, objects) = {
            let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            let scope = Scope::open(&connection, project)?;
            scope.permits()?;
            if &scope.config.identity != provider.identity() {
                return Err(Failure::WrongSpace.into());
            }
            (
                scope,
                match object {
                    Some(id) => vec![id.to_string()],
                    None => object_page(&connection, project, after, budget.max_objects + 1)?,
                },
            )
        };
        let mut report = IndexReport {
            partial: objects.len() > budget.max_objects,
            ..Default::default()
        };
        for object in objects.iter().take(budget.max_objects) {
            cancelled(stop)?;
            let (input, existing) = {
                let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                let current = Scope::open(&connection, project)?;
                current.permits()?;
                if !current.same(&scope) {
                    return Err(Failure::Stale.into());
                }
                let input = source(&connection, project, object)?;
                let existing = input
                    .documents
                    .iter()
                    .map(|(endpoint, text)| {
                        match vector(
                            &connection,
                            project,
                            &scope,
                            endpoint,
                            input.generation,
                            text,
                            false,
                        )? {
                            Some(found) => Ok(Some(found)),
                            None => same_text(
                                &connection,
                                project,
                                &scope,
                                endpoint,
                                input.generation,
                                text,
                            ),
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                (input, existing)
            };
            report.incomplete_claim_objects += usize::from(!input.claims_complete);
            let claim_ids = input
                .documents
                .iter()
                .filter_map(|(endpoint, _)| endpoint.claim.as_deref())
                .collect::<Vec<_>>();
            let claim_ids = serde_json::to_string(&claim_ids).expect("only string slices");
            let mut finished = true;
            for (documents, reuse) in input.documents.chunks(16).zip(existing.chunks(16)) {
                cancelled(stop)?;
                let positions: Vec<_> = reuse
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| (v.is_none() && documents[i].1.len() <= 8192).then_some(i))
                    .collect();
                let mut results: Vec<_> = reuse
                    .iter()
                    .map(|item| item.clone().ok_or(Failure::Malformed))
                    .collect();
                if !positions.is_empty() {
                    let texts: Vec<_> = positions.iter().map(|&i| documents[i].1.clone()).collect();
                    let estimated: u64 = texts.iter().map(|text| text.len() as u64).sum();
                    let bound = report.estimated_tokens.saturating_add(estimated);
                    let pricing = if scope.config.identity.mode == ExecutionMode::Local {
                        Some(0)
                    } else {
                        budget.rate
                    };
                    if report.requests >= budget.max_requests
                        || bound > budget.max_input_tokens
                        || budget
                            .max_cost_microusd
                            .is_some_and(|max| pricing.is_none_or(|rate| price(bound, rate) > max))
                    {
                        report.partial = true;
                        *report.failures.entry(Failure::Budget).or_default() += positions.len();
                        finished = false;
                        break;
                    }
                    self.check_graph_batch(project, &scope, object, &input)?;
                    report.requests += 1;
                    report.estimated_tokens = bound;
                    let response = await_batch(provider, &texts, stop, || {
                        let connection =
                            self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                        let current = Scope::open(&connection, project)?;
                        current.permits()?;
                        if !current.same(&scope) {
                            return Err(Failure::Stale.into());
                        }
                        Ok(())
                    })
                    .await?;
                    match response {
                        Ok(batch)
                            if batch.provider == scope.config.identity.provider
                                && batch.model == scope.config.identity.model
                                && batch.model_revision == scope.config.identity.revision
                                && batch.inputs.len() == positions.len() =>
                        {
                            let actual = batch.input_tokens.unwrap_or(estimated);
                            report.reported_tokens = report
                                .reported_tokens
                                .saturating_add(batch.input_tokens.unwrap_or(0));
                            report.unmetered_requests += usize::from(batch.input_tokens.is_none());
                            report.estimated_tokens = report
                                .estimated_tokens
                                .saturating_add(actual.saturating_sub(estimated));
                            for (index, output) in positions.into_iter().zip(batch.inputs) {
                                results[index] =
                                    output.ok_or(Failure::PartialBatch).and_then(|v| {
                                        normalize(v, scope.config.identity.dimensions as usize)
                                    });
                            }
                        }
                        other => {
                            report.unmetered_requests += 1;
                            let failure = other.err().unwrap_or(Failure::WrongSpace);
                            if failure == Failure::Interrupted && stop.load(Ordering::Relaxed) {
                                return Err(failure.into());
                            }
                            for index in positions {
                                results[index] = Err(failure);
                            }
                        }
                    }
                    report.cost_microusd = pricing.map(|rate| price(report.estimated_tokens, rate));
                }
                cancelled(stop)?;
                self.journaled_write(|writer| writer.domain(|connection| {
                    validate_batch(connection,project,&scope,object,&input)?;
                    // Prune detached claim IDs after synchronizing with the current projection.
                    connection.execute("DELETE FROM cg2_embeddings WHERE project_id=?1 AND object_id=?2 AND claim_id<>''
                        AND claim_id NOT IN (SELECT value FROM json_each(?3))",params![project,object,claim_ids])?;
                    for ((endpoint,text),result) in documents.iter().zip(&results) {
                        save(connection,project,&scope,input.generation,endpoint,text,result)?;
                    }
                    Ok::<_,IndexError>(())
                })).map_err(JournaledError::flatten)?;
                for (result, reused) in results.iter().zip(reuse) {
                    match result {
                        Ok(_) => {
                            report.ready += 1;
                            report.reused += usize::from(reused.is_some());
                        }
                        Err(failure) => {
                            report.partial = true;
                            *report.failures.entry(*failure).or_default() += 1;
                        }
                    }
                }
            }
            if !finished {
                break;
            }
            report.objects += 1;
            report.next_after = Some(object.clone());
        }
        Ok(report)
    }

    fn check_graph_batch(
        &self,
        project: &str,
        scope: &Scope,
        object: &str,
        input: &Source,
    ) -> Result<()> {
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        validate_batch(&connection, project, scope, object, input)
    }

    /// Existing edges are read-only context. Candidate writes and production
    /// inference are outside this interface.
    pub(crate) fn discover_graph_candidates(
        &self,
        project: &str,
        focus: &str,
        policy: &Policy,
        stop: &AtomicBool,
    ) -> Result<Discovery> {
        if !policy.valid() {
            return Err(Failure::Budget.into());
        }
        cancelled(stop)?;
        let (scope, documents, graph, graph_truncated, partial_claims, truncated) = {
            let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            let scope = Scope::open(&connection, project)?;
            let focus_source = source(&connection, project, focus)?;
            let mut ids = object_page(&connection, project, "", policy.max_objects + 1)?;
            ids.retain(|id| id != focus);
            let mut truncated = ids.len() >= policy.max_objects;
            ids.truncate(policy.max_objects - 1);
            let object_slots = (ids.len() + 1).min(policy.max_documents);
            let mut partial_claims = false;
            let mut objects = Vec::new();
            let mut claims = Vec::new();
            let mut statuses = BTreeMap::new();
            let mut coordinates = 0usize;
            let object_lexical_bytes = policy
                .max_lexical_bytes
                .min(object_slots.saturating_mul(9000));
            let lexical_caps = [
                object_lexical_bytes,
                policy.max_lexical_bytes - object_lexical_bytes,
            ];
            let mut lexical_bytes = [0usize; 2];
            let semantic = scope.permits().is_ok();
            for item in std::iter::once(Ok(focus_source))
                .chain(ids.iter().map(|id| source(&connection, project, id)))
            {
                cancelled(stop)?;
                let item = item?;
                partial_claims |= !item.claims_complete;
                for (endpoint, text) in item.documents {
                    let claim = endpoint.claim.is_some();
                    let kind = usize::from(claim);
                    let target = if claim { &mut claims } else { &mut objects };
                    let cap = if claim {
                        policy.max_documents.saturating_sub(object_slots)
                    } else {
                        policy.max_documents
                    };
                    if target.len() >= cap
                        || lexical_bytes[kind].saturating_add(text.len()) > lexical_caps[kind]
                    {
                        truncated = true;
                        partial_claims |= claim;
                        continue;
                    }
                    lexical_bytes[kind] += text.len();
                    let dimensions = scope.config.identity.dimensions as usize;
                    let embedding = if semantic
                        && coordinates.saturating_add(dimensions) <= policy.max_vector_coordinates
                    {
                        vector(
                            &connection,
                            project,
                            &scope,
                            &endpoint,
                            item.generation,
                            &text,
                            true,
                        )?
                    } else {
                        truncated |= semantic;
                        None
                    };
                    if embedding.is_some() {
                        coordinates += dimensions;
                    }
                    statuses.insert(
                        endpoint.object.clone(),
                        (
                            item.revision.clone(),
                            item.generation,
                            item.projection.clone(),
                        ),
                    );
                    target.push(Document {
                        endpoint,
                        text,
                        vector: embedding,
                    });
                }
            }
            objects.extend(claims);
            let documents = objects;
            let (graph, graph_truncated) = neighborhood(&connection, project, focus, policy, stop)?;
            (
                scope,
                (
                    documents,
                    statuses,
                    super::graph_v2_evolution::discovery_frontier(&connection, project)
                        .map_err(|_| Failure::Budget)?,
                ),
                graph,
                graph_truncated,
                partial_claims,
                truncated,
            )
        };
        let (documents, statuses, frontier) = documents;
        let mut result = retrieval::discover(
            &documents,
            focus,
            &graph,
            graph_truncated,
            partial_claims,
            truncated,
            policy,
            stop,
        )
        .map_err(|error| match error {
            retrieval::SearchError::Cancelled => Failure::Interrupted,
            _ => Failure::Malformed,
        })?;
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        if !Scope::open(&connection, project)?.same(&scope) {
            return Err(Failure::Stale.into());
        }
        let mut checked = BTreeSet::from([focus]);
        for candidate in &result.candidates {
            checked.insert(&candidate.pair.other.object);
        }
        for object in checked {
            cancelled(stop)?;
            let item = source(&connection, project, object)?;
            if statuses.get(object) != Some(&(item.revision, item.generation, item.projection)) {
                return Err(Failure::Stale.into());
            }
        }
        result.diagnostics["frontier"] = serde_json::json!(frontier);
        result.stamp = Some(retrieval::DiscoveryStamp {
            project: project.into(),
            epoch: scope.updated,
            objects: statuses,
        });
        Ok(result)
    }
}

fn validate_batch(
    connection: &Connection,
    project: &str,
    scope: &Scope,
    object: &str,
    input: &Source,
) -> Result<()> {
    let current = Scope::open(connection, project)?;
    current.permits()?;
    if !current.same(scope) || !source(connection, project, object)?.same(input) {
        return Err(Failure::Stale.into());
    }
    Ok(())
}

async fn await_batch(
    provider: &dyn Provider,
    texts: &[String],
    stop: &AtomicBool,
    validate: impl Fn() -> Result<()>,
) -> Result<std::result::Result<crate::graph_v2::embedding::Batch, Failure>> {
    let mut pending = provider.embed(texts);
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(35);
    loop {
        cancelled(stop)?;
        validate()?;
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Ok(Err(Failure::Timeout));
        }
        let next = (now + std::time::Duration::from_millis(50)).min(deadline);
        if let Ok(result) = tokio::time::timeout_at(next, &mut pending).await {
            return Ok(result);
        }
    }
}

fn neighborhood(
    connection: &Connection,
    project: &str,
    focus: &str,
    policy: &Policy,
    stop: &AtomicBool,
) -> Result<(BTreeMap<String, usize>, bool)> {
    let mut frontier = VecDeque::from([(focus.to_owned(), 0)]);
    let mut visited = BTreeSet::from([focus.to_owned()]);
    let mut result = BTreeMap::new();
    let mut truncated = false;
    let mut query = connection.prepare(
        "SELECT DISTINCT other.id FROM relations r JOIN knowledge_objects other ON other.id=
            CASE WHEN r.source_object_id=?1 THEN r.target_object_id ELSE r.source_object_id END
         WHERE (r.source_object_id=?1 OR r.target_object_id=?1) AND other.project_id=?2
           AND (?4=0 OR r.origin='user')
         ORDER BY other.id LIMIT ?3",
    )?;
    while let Some((object, depth)) = frontier.pop_front() {
        cancelled(stop)?;
        if depth >= policy.graph_hops {
            continue;
        }
        let neighbors = query.query_map(
            params![object, project, policy.graph_nodes as i64 + 2, depth as i64],
            |row| row.get::<_, String>(0),
        )?;
        for neighbor in neighbors {
            let neighbor = neighbor?;
            if !visited.insert(neighbor.clone()) {
                continue;
            }
            if result.len() >= policy.graph_nodes {
                truncated = true;
                break;
            }
            result.insert(neighbor.clone(), depth + 1);
            frontier.push_back((neighbor, depth + 1));
        }
    }
    Ok((result, truncated))
}

#[cfg(test)]
#[path = "graph_v2_index_tests.rs"]
mod tests;
