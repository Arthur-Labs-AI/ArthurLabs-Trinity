//! Project-scoped, read-only graph projections for application IPC.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{
    capture_store::CaptureStore,
    graph_v2_claims::{current_source, projection_in},
    graph_v2_classification::{current, decode},
    graph_v2_evolution::source_progress,
    graph_v2_store::has_embedding,
    graph_v2_verification::Edge,
    journal::JournaledError,
    project_store::open_project_in,
};
use crate::graph_v2::{
    claims::{ExtractionStatus, Span},
    decision::{Evidence, Verdict},
    ontology::{Direction, RelationKind},
    verification::{diagnostic_policy, Reason, Status},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Node {
    id: String,
    statement: String,
    title: String,
    object_id: String,
    revision: String,
    extractor: String,
    extraction_status: ExtractionStatus,
    anchors: Vec<Span>,
    context: Vec<Span>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Classification {
    provider: String,
    model: String,
    verdict: Verdict,
    confidence: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Relation {
    id: String,
    version: i64,
    source: String,
    target: String,
    source_object_id: String,
    target_object_id: String,
    created_at: String,
    source_statement: String,
    target_statement: String,
    direction: Direction,
    kind: RelationKind,
    status: Status,
    diagnostic: bool,
    reason: Reason,
    verification_diagnostics: Vec<String>,
    evidence_policy: String,
    evidence: Vec<Evidence>,
    classification: Option<Classification>,
    system_one: Option<Classification>,
    verifier: Option<String>,
    updated_at: String,
    source_revision: String,
    target_revision: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GraphPage {
    nodes: Vec<Node>,
    relations: Vec<Relation>,
    next_node: Option<String>,
    next_relation: Option<String>,
}

pub(crate) type AppResult<T> = Result<T, &'static str>;
pub(crate) const READ_ERROR: &str = "graph_storage_unavailable";

fn visible(c: &Connection, project: &str, edge: &Edge) -> rusqlite::Result<bool> {
    let input = &edge.observation.input;
    c.query_row(
        "SELECT count(*)=2 FROM knowledge_objects WHERE project_id=?1 AND id IN (?2,?3)",
        params![
            project,
            input.a.snapshot.key.object.0,
            input.b.snapshot.key.object.0
        ],
        |row| row.get(0),
    )
}

fn relation(edge: Edge) -> AppResult<Relation> {
    let input = &edge.observation.input;
    let (source, target) = edge
        .kind
        .endpoints(edge.direction, &input.pair.a.0, &input.pair.b.0)
        .map_err(|_| READ_ERROR)?;
    let (first, second) = if source == input.pair.a.0 {
        (&input.a, &input.b)
    } else {
        (&input.b, &input.a)
    };
    let diagnostic = diagnostic_policy(&edge.policy);
    let status = if diagnostic && edge.status == Status::Verified {
        Status::Suggested
    } else if edge.status == Status::Verified && !edge.trusted_verified() {
        Status::ReviewRequired
    } else {
        edge.status
    };
    let summary = |s: &crate::graph_v2::classification::Semantic| {
        let j = &s.judgement;
        Classification {
            provider: j.provider.clone(),
            model: j.model.clone(),
            verdict: j.verdict,
            confidence: j.confidence.self_reported,
        }
    };
    Ok(Relation {
        id: edge.id,
        version: edge.version,
        source: source.into(),
        target: target.into(),
        source_object_id: first.snapshot.key.object.0.clone(),
        target_object_id: second.snapshot.key.object.0.clone(),
        created_at: edge.created_at,
        source_statement: first.claim.statement.clone(),
        target_statement: second.claim.statement.clone(),
        direction: edge.direction,
        kind: edge.kind,
        status,
        diagnostic,
        reason: edge.reason,
        verification_diagnostics: crate::graph_v2::verification::proof_diagnostics(
            &edge.observation,
            edge.assessment.as_ref(),
            &edge.policy,
        ),
        evidence_policy: edge.policy,
        evidence: edge.evidence,
        classification: edge.observation.effective.as_ref().map(summary),
        system_one: edge.observation.one.as_ref().map(summary),
        verifier: edge.verifier.map(|v| v.model),
        updated_at: edge.updated_at,
        source_revision: first.snapshot.key.revision.0.clone(),
        target_revision: second.snapshot.key.revision.0.clone(),
    })
}

impl CaptureStore {
    pub(crate) fn app_graph_page(
        &self,
        project: &str,
        node_after: Option<&str>,
        edge_after: Option<&str>,
    ) -> AppResult<GraphPage> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        let mut nodes = Vec::new();
        let mut next_node = None;
        if let Some(after) = node_after {
            if has_embedding(&c, project).map_err(|_| READ_ERROR)? {
                let mut query = c
                    .prepare(
                        "SELECT p.object_id FROM cg2_claim_projections p
                     JOIN knowledge_objects o ON o.id=p.object_id AND o.project_id=p.project_id
                       AND o.current_revision_id=p.revision_id
                     WHERE p.project_id=?1 AND p.object_id>?2 ORDER BY p.object_id LIMIT 65",
                    )
                    .map_err(|_| READ_ERROR)?;
                let objects = query
                    .query_map(params![project, after], |row| row.get::<_, String>(0))
                    .map_err(|_| READ_ERROR)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(|_| READ_ERROR)?;
                let more = objects.len() > 64;
                for object in objects.into_iter().take(64) {
                    let source = current_source(&c, project, &object).map_err(|_| READ_ERROR)?;
                    let snapshot = source.snapshot();
                    let projection = projection_in(&c, &source)
                        .map_err(|_| READ_ERROR)?
                        .ok_or("graph_source_changed")?;
                    if more {
                        next_node = Some(object.clone());
                    }
                    nodes.extend(projection.extraction.claims.into_iter().map(|claim| Node {
                        id: claim.id.0,
                        statement: claim.statement,
                        title: snapshot.title.clone(),
                        object_id: object.clone(),
                        revision: snapshot.key.revision.0.clone(),
                        extractor: projection.extractor.clone(),
                        extraction_status: projection.extraction.status,
                        anchors: claim.anchors,
                        context: claim.context,
                    }));
                }
            }
        }
        let mut relations = Vec::new();
        let mut next_relation = None;
        if let Some(after) = edge_after {
            let mut query = c.prepare(
                "SELECT payload FROM cg2_claim_relations WHERE project_id=?1 AND id>?2 ORDER BY id LIMIT 129"
            ).map_err(|_| READ_ERROR)?;
            let rows = query
                .query_map(params![project, after], |row| row.get::<_, String>(0))
                .map_err(|_| READ_ERROR)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| READ_ERROR)?;
            let more = rows.len() > 128;
            for row in rows.into_iter().take(128) {
                let mut edge: Edge = decode(&row).map_err(|_| READ_ERROR)?;
                if more {
                    next_relation = Some(edge.id.clone());
                }
                if !visible(&c, project, &edge).map_err(|_| READ_ERROR)? {
                    continue;
                }
                if matches!(
                    edge.status,
                    Status::Verified | Status::Suggested | Status::Deferred
                ) && current(&c, &edge.observation.input).is_err()
                {
                    edge.status = Status::Stale;
                    edge.reason = Reason::Stale;
                }
                relations.push(relation(edge)?);
            }
        }
        Ok(GraphPage {
            nodes,
            relations,
            next_node,
            next_relation,
        })
    }

    pub(crate) fn app_graph_history(
        &self,
        project: &str,
        id: &str,
        before: Option<i64>,
    ) -> AppResult<Vec<Relation>> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        let mut query = c
            .prepare(
                "SELECT h.payload FROM cg2_relation_history h
             JOIN cg2_claim_relations e ON e.id=h.relation_id
             WHERE e.project_id=?1 AND h.relation_id=?2 AND h.version<?3
             ORDER BY h.version DESC LIMIT 32",
            )
            .map_err(|_| READ_ERROR)?;
        let rows = query
            .query_map(params![project, id, before.unwrap_or(i64::MAX)], |r| {
                r.get::<_, String>(0)
            })
            .map_err(|_| READ_ERROR)?;
        let mut out = Vec::new();
        for row in rows {
            let row = row.map_err(|_| READ_ERROR)?;
            let edge: Edge = serde_json::from_str(&row).map_err(|_| READ_ERROR)?;
            if visible(&c, project, &edge).map_err(|_| READ_ERROR)? {
                out.push(relation(edge)?);
            }
        }
        Ok(out)
    }

    pub(crate) fn app_graph_access(&self, project: &str) -> AppResult<()> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project)
            .map(|_| ())
            .map_err(|_| "graph_project_unavailable")
    }

    pub(crate) fn app_graph_enrolled(&self, project: &str) -> AppResult<bool> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        c.query_row(
            "SELECT 1 FROM cg2_evolution_projects WHERE project_id=?1",
            [project],
            |_| Ok(true),
        )
        .optional()
        .map(|v| v.unwrap_or(false))
        .map_err(|_| READ_ERROR)
    }

    pub(crate) fn app_graph_next_work(&self, project: &str) -> AppResult<Option<i64>> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        c.query_row(
            "SELECT min(coalesce(j.due,0)) FROM cg2_evolution_sources s
             JOIN cg2_evolution_projects p ON p.project_id=s.project_id
             LEFT JOIN cg2_evolution_jobs j ON j.project_id=s.project_id AND j.object_id=s.object_id
                 AND j.source_generation=s.generation AND j.project_generation=p.generation
             WHERE s.project_id=?1 AND s.generation>s.consumed",
            [project],
            |row| row.get(0),
        )
        .map_err(|_| READ_ERROR)
    }

    pub(crate) fn app_graph_current_incomplete(&self, project: &str) -> AppResult<bool> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        let (queued, incomplete, _) = source_progress(&c, project).map_err(|_| READ_ERROR)?;
        Ok(queued > 0 || incomplete > 0)
    }

    pub(crate) fn app_graph_has_overrun(&self) -> AppResult<bool> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        c.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM cg2_semantic_runs r JOIN cg2_semantic_requests a ON a.run_id=r.id
                    WHERE json_extract(r.manifest,'$.policy.version') IN (?1,?2,?3)
                        AND json_extract(a.accounting,'$.failure')='cost_overrun'
                UNION ALL
                SELECT 1 FROM cg2_semantic_runs r JOIN cg2_verification_attempts a ON a.run_id=r.id
                    WHERE json_extract(r.manifest,'$.policy.version') IN (?1,?2,?3) AND
                        (a.state='overrun' OR json_extract(a.accounting,'$.failure')='cost_overrun')
                UNION ALL
                SELECT 1 FROM cg2_evolution_jobs WHERE json_extract(diagnostic,'$.reasons')
                  LIKE '%embedding_accounting_overrun%'
            )",
            [
                crate::graph_v2::classification::APP_DIAGNOSTIC_ROUTING,
                crate::graph_v2::classification::MUSE_DIAGNOSTIC_ROUTING,
                crate::graph_v2::classification::MUSE_SELECTIVE_NEGATIVE_DIAGNOSTIC,
            ],
            |row| row.get(0),
        )
        .map_err(|_| READ_ERROR)
    }

    pub(crate) fn app_graph_provider_changed(
        &self,
        project: &str,
        language_provider: &str,
    ) -> AppResult<bool> {
        let c = self.connection.lock().map_err(|_| READ_ERROR)?;
        open_project_in(&c, project).map_err(|_| "graph_project_unavailable")?;
        graph_provider_changed(&c, project, language_provider).map_err(|_| READ_ERROR)
    }

    pub(crate) fn grant_app_graph(
        &self,
        project: &str,
        language_provider: &str,
        enabled: bool,
    ) -> AppResult<()> {
        self.journaled_write(|writer| writer.domain(|c| -> Result<_, super::graph_v2_classification::Error> {
            open_project_in(c, project)?;
            if enabled && graph_provider_changed(c, project, language_provider)? {
                c.execute("UPDATE cg2_semantic_permissions SET enabled=0,generation=generation+1
                    WHERE project_id=?1 AND stage='two' AND provider<>?2 AND enabled=1", params![project,language_provider])?;
                c.execute("UPDATE cg2_verification_permissions SET enabled=0,generation=generation+1
                    WHERE project_id=?1 AND provider<>?2 AND enabled=1", params![project,language_provider])?;
                c.execute("UPDATE cg2_evolution_projects SET generation=generation+1,events=events+1 WHERE project_id=?1", [project])?;
                c.execute("UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed' WHERE project_id=?1", [project])?;
            }
            for (provider, stage) in [("drex", "one"), (language_provider, "two")] {
                c.execute("INSERT INTO cg2_semantic_permissions(project_id,provider,stage,enabled,generation)
                    VALUES(?1,?2,?3,?4,1) ON CONFLICT(project_id,provider,stage) DO UPDATE
                    SET enabled=excluded.enabled,generation=generation+1 WHERE enabled<>excluded.enabled",
                    params![project,provider,stage,enabled])?;
            }
            c.execute("INSERT INTO cg2_verification_permissions VALUES(?1,?2,?3,1)
                ON CONFLICT(project_id,provider) DO UPDATE SET enabled=excluded.enabled,generation=generation+1
                WHERE enabled<>excluded.enabled", params![project,language_provider,enabled])?;
            Ok(())
        })).map_err(|_: JournaledError<super::graph_v2_classification::Error>| READ_ERROR)
    }
}

fn graph_provider_changed(c: &Connection, project: &str, provider: &str) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS(SELECT 1 FROM cg2_semantic_permissions
            WHERE project_id=?1 AND stage='two' AND provider<>?2 AND enabled=1)",
        params![project, provider],
        |row| row.get(0),
    )
}
