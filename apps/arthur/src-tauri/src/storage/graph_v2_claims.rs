//! Device-local derived projections on the authoritative store connection.
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::graph_v2::claims::{
    ClaimExtractor, Extraction, ExtractionFailure, ExtractionStatus, ObjectId, ProjectId,
    RevisionId, RevisionKey, Snapshot,
};
use crate::graph_v2::{CLAIMS_VERSION, ONTOLOGY_VERSION};

use super::capture_store::{CaptureStore, StoreError};
use super::graph_v2_store::has_embedding;
use super::journal::JournaledError;
use super::lineage_store::revision_for;
use super::project_store::{open_project_in, ProjectError};

#[derive(Debug)]
pub(crate) struct ProjectionInput {
    snapshot: Snapshot,
    source_digest: String,
    previous: Option<Projection>,
    membership_generation: i64,
}

impl ProjectionInput {
    pub(crate) fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Projection {
    pub extraction: Extraction,
    pub fingerprint: String,
    pub extractor: String,
}

#[derive(Debug)]
pub(crate) enum ProjectionError {
    Project(ProjectError),
    StaleSource,
    StaleProjection,
    Invalid(&'static str),
    Provider(ExtractionFailure),
    Database(StoreError),
}

impl From<StoreError> for ProjectionError {
    fn from(error: StoreError) -> Self {
        Self::Database(error)
    }
}

impl From<rusqlite::Error> for ProjectionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error.into())
    }
}

impl From<ProjectError> for ProjectionError {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}

type Result<T> = std::result::Result<T, ProjectionError>;

fn require_project(connection: &Connection, project: &str) -> Result<()> {
    open_project_in(connection, project)?;
    if !has_embedding(connection, project)? {
        return Err(ProjectError::GraphPaused.into());
    }
    Ok(())
}

pub(super) fn current_source(
    connection: &Connection,
    project: &str,
    object: &str,
) -> Result<ProjectionInput> {
    let head: Option<(String, i64)> = connection
        .query_row(
            "SELECT o.current_revision_id,COALESCE(g.generation,0) FROM knowledge_objects o
         LEFT JOIN cg2_membership_generation g ON g.object_id=o.id
         WHERE o.project_id=?1 AND o.id=?2 AND o.current_revision_id IS NOT NULL",
            params![project, object],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (revision, membership_generation) = head.ok_or(ProjectionError::StaleSource)?;
    let source = revision_for(connection, &revision)?;
    if source.object_id != object {
        return Err(ProjectionError::StaleSource);
    }
    let snapshot = Snapshot {
        key: RevisionKey {
            project: ProjectId(project.into()),
            object: ObjectId(object.into()),
            revision: RevisionId(revision),
        },
        title: source.title,
        body: source.body,
    };
    let bytes = serde_json::to_vec(&(CLAIMS_VERSION, ONTOLOGY_VERSION, &snapshot))
        .map_err(|_| ProjectionError::Invalid("invalid fingerprint input"))?;
    Ok(ProjectionInput {
        source_digest: format!("{:x}", Sha256::digest(bytes)),
        previous: None,
        snapshot,
        membership_generation,
    })
}

fn projection_fingerprint(source: &ProjectionInput, extractor: &str) -> String {
    let mut hash = Sha256::new();
    // The source digest has a fixed width. The remaining bytes are the
    // adapter's version, including provider/model and extraction template.
    hash.update(&source.source_digest);
    hash.update(extractor.as_bytes());
    format!("{:x}", hash.finalize())
}

pub(super) fn projection_in(
    connection: &Connection,
    source: &ProjectionInput,
) -> Result<Option<Projection>> {
    let key = &source.snapshot.key;
    let row: Option<(String, String, String)> = connection
        .query_row(
            "SELECT fingerprint,extractor,payload FROM cg2_claim_projections
         WHERE project_id=?1 AND object_id=?2 AND revision_id=?3",
            params![key.project.0, key.object.0, key.revision.0],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    row.map(|(fingerprint, extractor, payload)| {
        if fingerprint != projection_fingerprint(source, &extractor) {
            return Err(ProjectionError::Invalid("stored fingerprint mismatch"));
        }
        let extraction: Extraction = serde_json::from_str(&payload)
            .map_err(|_| ProjectionError::Invalid("invalid stored extraction"))?;
        extraction
            .validate(&source.snapshot)
            .map_err(ProjectionError::Invalid)?;
        Ok(Projection {
            extraction,
            fingerprint,
            extractor,
        })
    })
    .transpose()
}

impl CaptureStore {
    pub(crate) fn graph_claim_source(
        &self,
        project: &str,
        object: &str,
    ) -> Result<ProjectionInput> {
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        require_project(&connection, project)?;
        let mut source = current_source(&connection, project, object)?;
        source.previous = projection_in(&connection, &source)?;
        Ok(source)
    }

    /// Shared by the extractor runner and fixture tests. No raw projection IPC.
    pub(crate) fn save_graph_claims(
        &self,
        input: &ProjectionInput,
        extractor: &str,
        mut extraction: Extraction,
    ) -> Result<Projection> {
        if extractor.trim().is_empty()
            || extractor.len() > 200
            || extractor.chars().any(char::is_control)
        {
            return Err(ProjectionError::Invalid("invalid extractor version"));
        }
        extraction
            .validate(&input.snapshot)
            .map_err(ProjectionError::Invalid)?;
        let key = &input.snapshot.key;
        let fingerprint = projection_fingerprint(input, extractor);
        // Native IDs are scoped to source, extractor version and claim content.
        for (index, claim) in extraction.claims.iter_mut().enumerate() {
            claim.id.0.clear();
            let bytes = serde_json::to_vec(&(&fingerprint, index, &claim))
                .map_err(|_| ProjectionError::Invalid("claim identity encoding failed"))?;
            claim.id.0 = format!("cg2:{:x}", Sha256::digest(bytes));
        }
        let payload = serde_json::to_string(&extraction)
            .map_err(|_| ProjectionError::Invalid("extraction encoding failed"))?;
        self.journaled_write(|scope| scope.domain(|connection| {
            require_project(connection, &key.project.0)?;
            let current = current_source(connection, &key.project.0, &key.object.0)?;
            if current.source_digest != input.source_digest || current.membership_generation != input.membership_generation {
                return Err(ProjectionError::StaleSource);
            }
            if let Some(previous) = projection_in(connection, &current)? {
                let same_version = previous.extractor == extractor;
                if !same_version && input.previous.as_ref().map(|projection| &projection.fingerprint) != Some(&previous.fingerprint) {
                    return Err(ProjectionError::StaleProjection);
                }
                if (previous.extraction.status == ExtractionStatus::Complete
                    && (same_version || extraction.status != ExtractionStatus::Complete))
                    || (previous.extraction.status == ExtractionStatus::Partial && extraction.status == ExtractionStatus::Failed)
                {
                    return Ok(previous);
                }
            }
            connection.execute(
                "INSERT INTO cg2_claim_projections(project_id,object_id,revision_id,fingerprint,extractor,payload)
                 VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(project_id,object_id,revision_id) DO UPDATE SET fingerprint=excluded.fingerprint,extractor=excluded.extractor,payload=excluded.payload
                 WHERE extractor<>excluded.extractor OR payload<>excluded.payload",
                params![key.project.0, key.object.0, key.revision.0, fingerprint, extractor, payload],
            )?;
            Ok(Projection { extraction: extraction.clone(), fingerprint: fingerprint.clone(), extractor: extractor.into() })
        })).map_err(JournaledError::flatten)
    }

    /// Acquire a snapshot, run the injected provider outside the SQL transaction,
    /// then persist only if revision and membership are still current.
    pub(crate) async fn project_graph_claims(
        &self,
        project: &str,
        object: &str,
        extractor: &dyn ClaimExtractor,
    ) -> Result<Projection> {
        let input = self.graph_claim_source(project, object)?;
        if let Some(previous) = &input.previous {
            if previous.extraction.status == ExtractionStatus::Complete
                && extractor.accepts_complete_projection(&previous.extractor)
            {
                return Ok(previous.clone());
            }
        }
        let output = extractor.extract(&input.snapshot).await.and_then(|output| {
            output
                .validate(&input.snapshot)
                .map_err(|_| ExtractionFailure::MalformedOutput)?;
            Ok(output)
        });
        match output {
            Ok(output) => self.save_graph_claims(&input, extractor.version(), output),
            Err(error) => {
                let saved = self.save_graph_claims(
                    &input,
                    extractor.version(),
                    Extraction {
                        version: CLAIMS_VERSION.into(),
                        key: input.snapshot.key.clone(),
                        status: ExtractionStatus::Failed,
                        claims: Vec::new(),
                    },
                )?;
                if saved.extraction.status == ExtractionStatus::Complete
                    && saved.extractor == extractor.version()
                {
                    return Ok(saved);
                }
                Err(ProjectionError::Provider(error))
            }
        }
    }

    pub(crate) fn current_graph_claims(
        &self,
        project: &str,
        object: &str,
    ) -> Result<Option<Projection>> {
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        require_project(&connection, project)?;
        projection_in(&connection, &current_source(&connection, project, object)?)
    }

    /// Keyset page of current projections. Historical rows never qualify, even
    /// when the revision change arrived via signed sync or restore.
    pub(crate) fn list_current_graph_claims(
        &self,
        project: &str,
        after: &str,
        limit: usize,
    ) -> Result<Vec<Projection>> {
        if !(1..=500).contains(&limit) {
            return Err(ProjectionError::Invalid("invalid projection page size"));
        }
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        require_project(&connection, project)?;
        let mut query = connection.prepare(
            "SELECT p.object_id FROM cg2_claim_projections p
             JOIN knowledge_objects o ON o.id=p.object_id AND o.project_id=p.project_id
                 AND o.current_revision_id=p.revision_id
             WHERE p.project_id=?1 AND p.object_id>?2 ORDER BY p.object_id LIMIT ?3",
        )?;
        let ids = query
            .query_map(params![project, after, limit as i64], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ids.iter()
            .map(|id| {
                projection_in(&connection, &current_source(&connection, project, id)?)?
                    .ok_or(ProjectionError::StaleSource)
            })
            .collect()
    }
}
