use rusqlite::{params, Connection, OptionalExtension};

use crate::graph_v2::project::{
    Availability, EmbeddingIdentity, ExecutionMode, Initialization, ProjectEmbedding,
};

use super::capture_store::{CaptureStore, StoreError};
use super::journal::JournaledError;
use super::knowledge_store::KnowledgeObject;
use super::migrations::INBOX_PROJECT_ID;
use super::project_store::{
    create_project_row, open_project_in, MoveConflict, Project, ProjectError,
};

type Result<T> = std::result::Result<T, ProjectError>;

fn raw_identity(connection: &Connection, project_id: &str) -> Result<Option<String>> {
    if project_id == INBOX_PROJECT_ID {
        return Ok(connection
            .query_row(
                "SELECT identity FROM cg2_inbox_embedding WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .optional()?);
    }
    connection
        .query_row(
            "SELECT graph_embedding FROM projects WHERE id=?1",
            [project_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(ProjectError::ProjectNotFound)
}

fn decode_identity(raw: &str) -> Result<EmbeddingIdentity> {
    EmbeddingIdentity::decode(raw).map_err(|reason| StoreError::Corrupt(reason.into()).into())
}

fn encode_identity(identity: &EmbeddingIdentity) -> Result<String> {
    let raw =
        serde_json::to_string(identity).map_err(|error| StoreError::Invalid(error.to_string()))?;
    decode_identity(&raw)?;
    Ok(raw)
}

fn set_state(
    connection: &Connection,
    project_id: &str,
    consent: bool,
    availability: Availability,
) -> Result<()> {
    let name = serde_json::to_value(availability)
        .map_err(|error| StoreError::Invalid(error.to_string()))?;
    connection.execute("INSERT INTO cg2_embedding_state(project_id,cloud_consent,availability,generation)
        VALUES(?1,?2,?3,1) ON CONFLICT(project_id) DO UPDATE SET cloud_consent=excluded.cloud_consent,
        availability=excluded.availability,generation=generation+1", params![project_id, consent, name.as_str()])?;
    Ok(())
}

pub(super) fn embedding_in(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<ProjectEmbedding>> {
    let Some(raw) = raw_identity(connection, project_id)? else {
        return Ok(None);
    };
    let identity = decode_identity(&raw)?;
    let state: Option<(bool, String, i64)> = connection.query_row(
        "SELECT cloud_consent,availability,generation FROM cg2_embedding_state WHERE project_id=?1",
        [project_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    let (cloud_consent, availability, generation) = match state {
        Some((consent, name, generation)) => {
            let availability = serde_json::from_value(serde_json::Value::String(name))
                .map_err(|error| StoreError::Corrupt(error.to_string()))?;
            (
                identity.mode == ExecutionMode::Cloud && consent,
                availability,
                generation,
            )
        }
        None => (false, Availability::Unchecked, 0),
    };
    let open: bool = connection.query_row(
        "SELECT archived_at IS NULL FROM projects WHERE id=?1",
        [project_id],
        |row| row.get(0),
    )?;
    let initialization = if open
        && availability == Availability::Available
        && (identity.mode == ExecutionMode::Local || cloud_consent)
    {
        Initialization::PendingIndex
    } else {
        Initialization::Paused
    };
    Ok(Some(ProjectEmbedding {
        identity,
        availability,
        initialization,
        cloud_consent,
        generation,
    }))
}

impl CaptureStore {
    pub(crate) fn graph_embedding(&self, project_id: &str) -> Result<Option<ProjectEmbedding>> {
        let connection = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        embedding_in(&connection, project_id)
    }

    pub(crate) fn create_graph_project(
        &self,
        name: &str,
        identity: &EmbeddingIdentity,
        consent: bool,
    ) -> Result<Project> {
        check_consent(identity.mode, consent)?;
        self.create_graph_project_with_state(name, identity, consent, Availability::Available)
    }

    #[cfg(test)]
    pub(super) fn stage_graph_project(
        &self,
        name: &str,
        identity: &EmbeddingIdentity,
    ) -> Result<Project> {
        self.create_graph_project_with_state(name, identity, false, Availability::Unchecked)
    }

    fn create_graph_project_with_state(
        &self,
        name: &str,
        identity: &EmbeddingIdentity,
        consent: bool,
        availability: Availability,
    ) -> Result<Project> {
        let raw = encode_identity(identity)?;
        self.journaled_write(|scope| {
            scope.domain(|connection| {
                let project = create_project_row(connection, name, Some(&raw))?;
                set_state(connection, &project.id, consent, availability)?;
                Ok(project)
            })
        })
        .map_err(JournaledError::flatten)
    }

    pub(crate) fn initialize_inbox_graph(
        &self,
        identity: &EmbeddingIdentity,
        consent: bool,
    ) -> Result<ProjectEmbedding> {
        let raw = encode_identity(identity)?;
        check_consent(identity.mode, consent)?;
        self.journaled_write(|scope| {
            scope.domain(|connection| {
                if raw_identity(connection, INBOX_PROJECT_ID)?.is_some() {
                    return Err(ProjectError::EmbeddingLocked);
                }
                connection.execute(
                    "INSERT INTO cg2_inbox_embedding(singleton,identity) VALUES(1,?1)",
                    [&raw],
                )?;
                set_state(
                    connection,
                    INBOX_PROJECT_ID,
                    consent,
                    Availability::Available,
                )?;
                embedding_in(connection, INBOX_PROJECT_ID)?.ok_or(ProjectError::GraphPaused)
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// The locked identity must still match what the caller just preflighted.
    /// Revocation bypasses the probe and invalidates the device's availability result.
    pub(crate) fn set_graph_embedding_state(
        &self,
        project_id: &str,
        expected: &ProjectEmbedding,
        consent: bool,
        availability: Availability,
    ) -> Result<ProjectEmbedding> {
        self.journaled_write(|scope| {
            scope.domain(|connection| {
                let current =
                    embedding_in(connection, project_id)?.ok_or(ProjectError::GraphPaused)?;
                if current.identity != expected.identity {
                    return Err(ProjectError::EmbeddingLocked);
                }
                if consent && current.generation != expected.generation {
                    return Err(ProjectError::EmbeddingSelectionRequired);
                }
                if consent && expected.identity.mode != ExecutionMode::Cloud {
                    return Err(ProjectError::EmbeddingSelectionRequired);
                }
                set_state(connection, project_id, consent, availability)?;
                embedding_in(connection, project_id)?.ok_or(ProjectError::GraphPaused)
            })
        })
        .map_err(JournaledError::flatten)
    }
}

fn check_consent(mode: ExecutionMode, consent: bool) -> Result<()> {
    if (mode == ExecutionMode::Cloud) != consent {
        return Err(ProjectError::EmbeddingSelectionRequired);
    }
    Ok(())
}

pub(super) fn guard_manual_move(
    connection: &Connection,
    object: &KnowledgeObject,
    destination: &str,
) -> Result<()> {
    let schema = connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?;
    if schema < 13 {
        return Ok(());
    }
    let involves_graph = raw_identity(connection, &object.project_id)?.is_some()
        || raw_identity(connection, destination)?.is_some();
    let mut query = connection.prepare(
        "SELECT r.id,r.kind,peer.id,peer.title,peer.project_id
         FROM relations r JOIN knowledge_objects peer
           ON peer.id=CASE WHEN r.source_object_id=?1 THEN r.target_object_id ELSE r.source_object_id END
         JOIN projects p ON p.id=peer.project_id
         WHERE r.origin='user' AND (r.source_object_id=?1 OR r.target_object_id=?1)
           AND peer.project_id<>?2 AND (?3 OR p.graph_embedding IS NOT NULL
             OR (p.id=?4 AND EXISTS (SELECT 1 FROM cg2_inbox_embedding)))
         ORDER BY r.id",
    )?;
    let conflicts = query
        .query_map(
            params![object.id, destination, involves_graph, INBOX_PROJECT_ID],
            |row| {
                Ok(MoveConflict {
                    relation_id: row.get(0)?,
                    kind: row.get(1)?,
                    other_object_id: row.get(2)?,
                    other_title: row.get(3)?,
                    other_project_id: row.get(4)?,
                })
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if conflicts.is_empty() {
        Ok(())
    } else {
        Err(ProjectError::ManualEdgeConflict(conflicts))
    }
}

pub(super) fn has_embedding(connection: &Connection, project: &str) -> Result<bool> {
    raw_identity(connection, project)?
        .as_deref()
        .map(decode_identity)
        .transpose()
        .map(|identity| identity.is_some())
}
