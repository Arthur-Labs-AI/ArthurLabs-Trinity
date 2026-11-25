//! CGv2.5 Phase 1a: affected-neighborhood discovery.
//!
//! CGv2 used one project-wide frontier: any vector change made every planned
//! source repeat discovery (38-39 delta jobs per single-idea edit in Phase 0c).
//! Here each planned source records a *relevance floor*, the weakest dense
//! similarity among its selected partners (or a minimum relevance when its
//! candidate budget was not full). When a source X changes, a planned source Y
//! is re-discovered only if:
//!
//! * X's new vectors clear Y's floor, or X and Y share enough content tokens
//!   (lexical / relation-cue channel), and Y has not already planned against
//!   X's current revision (newly relevant neighbor, reverse retrieval
//!   dependency); or
//! * Y previously planned against an older revision of X and Y's candidate set
//!   was budget-bounded, so removing X can admit a new partner (removed
//!   relationship).
//!
//! Every other source keeps its plan. Edges incident to X are already
//! invalidated by X's own job. When the affected set exceeds its cap, the
//! highest-scoring sources are queued and one bounded project-wide
//! reconciliation pass is requested for quiescence.
use super::capture_store::CaptureStore;
use super::capture_store::StoreError;
use super::graph_v2_classification::Result;
use super::graph_v2_index::{content_tokens, current_text, current_vectors, max_cosine};
use crate::graph_v2::classification::fingerprint;
use crate::graph_v2::classification::Failure;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const VERSION: &str = "cg25.scoped.1";
/// Minimum dense relevance for sources whose candidate budget was not full.
pub(crate) const RELEVANCE_MIN: f64 = 0.35;
/// Content-token Jaccard that counts as lexical relevance on its own.
pub(crate) const LEXICAL_MIN: f64 = 0.20;
/// Most sources one change may queue directly.
pub(crate) const AFFECTED_CAP: usize = 16;

/// What a planned source records about its own discovery.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct ScopedPlan {
    pub version: String,
    /// Lowest dense similarity among selected partners (`None`: no partners).
    pub floor: Option<f64>,
    /// The candidate budget was exhausted, so lower-ranked partners exist.
    pub bounded: bool,
    /// Partner object -> revision planned against.
    pub partners: BTreeMap<String, String>,
    /// Project sources that were not yet indexed when this source planned.
    /// Such a source could not be nominated, so it is revisited exactly once
    /// it plans (the cold-start late-partner case), regardless of relevance.
    #[serde(default)]
    pub unindexed: BTreeSet<String>,
}

impl ScopedPlan {
    /// The similarity a newcomer must reach to enter this source's candidates.
    pub(crate) fn admission(&self) -> f64 {
        match (self.floor, self.bounded) {
            (Some(floor), true) => floor,
            (Some(floor), false) => floor.min(RELEVANCE_MIN),
            (None, _) => RELEVANCE_MIN,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ScopedReport {
    pub examined: usize,
    pub newly_relevant: Vec<String>,
    pub late_partner: Vec<String>,
    pub removed_partner: Vec<String>,
    pub queued: usize,
    pub already_pending: usize,
    pub overflow: usize,
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f64 / union as f64
}

/// Build the scoped record for a plan: the focus's similarity to each selected partner.
pub(crate) fn plan_record(
    c: &Connection,
    project: &str,
    focus: &str,
    partners: &BTreeMap<String, String>,
    bounded: bool,
) -> Result<ScopedPlan> {
    let mine = current_vectors(c, project, focus).map_err(|_| Failure::Unavailable)?;
    let mut floor: Option<f64> = None;
    for object in partners.keys() {
        let theirs = current_vectors(c, project, object).unwrap_or_default();
        let score = max_cosine(&mine, &theirs);
        if score.is_finite() && score > f64::MIN {
            floor = Some(floor.map_or(score, |f| f.min(score)));
        }
    }
    let mut unindexed = BTreeSet::new();
    let mut query = c.prepare("SELECT id FROM knowledge_objects WHERE project_id=?1 AND id<>?2")?;
    let objects = query
        .query_map(params![project, focus], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for object in objects {
        if !super::graph_v2_index::object_indexed(c, project, &object).unwrap_or(false) {
            unindexed.insert(object);
        }
    }
    Ok(ScopedPlan {
        version: VERSION.into(),
        floor,
        bounded,
        partners: partners.clone(),
        unindexed,
    })
}

/// Latest scoped record of every other planned, fully indexed source.
fn planned_neighbors(
    c: &Connection,
    project: &str,
    focus: &str,
) -> Result<Vec<(String, ScopedPlan)>> {
    let mut query = c.prepare(
        "SELECT j.object_id, j.plan FROM cg2_evolution_jobs j
         WHERE j.project_id=?1 AND j.object_id<>?2 AND j.plan IS NOT NULL
           AND j.source_generation=(SELECT max(k.source_generation) FROM cg2_evolution_jobs k
               WHERE k.project_id=j.project_id AND k.object_id=j.object_id AND k.plan IS NOT NULL)",
    )?;
    let rows = query
        .query_map(params![project, focus], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (object, raw) in rows {
        if !seen.insert(object.clone()) {
            continue;
        }
        let plan: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
        if let Some(scoped) = plan
            .get("discovery")
            .and_then(|d| d.get("scoped"))
            .and_then(|s| serde_json::from_value::<ScopedPlan>(s.clone()).ok())
        {
            if scoped.version == VERSION
                && super::graph_v2_index::object_indexed(c, project, &object).unwrap_or(false)
            {
                out.push((object, scoped));
            }
        }
    }
    Ok(out)
}

/// Partners the focus nominated in its latest scoped plan.
fn planned_neighbors_of(c: &Connection, project: &str, focus: &str) -> Result<BTreeSet<String>> {
    let raw: Option<String> = c
        .query_row(
            "SELECT plan FROM cg2_evolution_jobs WHERE project_id=?1 AND object_id=?2 AND plan IS NOT NULL
             ORDER BY source_generation DESC LIMIT 1",
            params![project, focus],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|plan| plan.get("discovery").and_then(|d| d.get("scoped")).cloned())
        .and_then(|s| serde_json::from_value::<ScopedPlan>(s).ok())
        .map(|plan| plan.partners.into_keys().collect())
        .unwrap_or_default())
}

fn current_revision(c: &Connection, project: &str, object: &str) -> Result<Option<String>> {
    Ok(c.query_row(
        "SELECT current_revision_id FROM knowledge_objects WHERE id=?1 AND project_id=?2",
        params![object, project],
        |r| r.get(0),
    )
    .optional()?)
}

impl CaptureStore {
    /// Queue discovery only for the sources a change of `focus` can affect.
    pub(crate) fn enqueue_scoped_deltas(&self, project: &str, focus: &str) -> Result<ScopedReport> {
        let (candidates, revision) = {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            let Some(revision) = current_revision(&c, project, focus)? else {
                return Ok(ScopedReport::default());
            };
            let mine = current_vectors(&c, project, focus).map_err(|_| Failure::Unavailable)?;
            let my_tokens = content_tokens(&current_text(&c, project, focus).unwrap_or_default());
            let mut candidates: Vec<(String, f64, &'static str)> = Vec::new();
            let mut report = ScopedReport::default();
            // The changed source's own new plan already covers every partner it
            // nominated; those pairs are evaluated from its side.
            let covered: BTreeSet<String> = planned_neighbors_of(&c, project, focus)?;
            for (object, scoped) in planned_neighbors(&c, project, focus)? {
                report.examined += 1;
                if covered.contains(&object) {
                    continue;
                }
                let planned_revision = scoped.partners.get(focus);
                if planned_revision == Some(&revision) {
                    continue; // already planned against this exact revision
                }
                if scoped.unindexed.contains(focus) {
                    candidates.push((object, f64::INFINITY, "late_partner"));
                    continue;
                }
                let theirs = current_vectors(&c, project, &object).unwrap_or_default();
                let dense = max_cosine(&mine, &theirs);
                let lexical = jaccard(
                    &my_tokens,
                    &content_tokens(&current_text(&c, project, &object).unwrap_or_default()),
                );
                if dense >= scoped.admission() || lexical >= LEXICAL_MIN {
                    candidates.push((object, dense.max(lexical), "newly_relevant"));
                } else if planned_revision.is_some() && scoped.bounded {
                    candidates.push((object, dense, "removed_partner"));
                }
            }
            drop(c);
            ((candidates, report), revision)
        };
        let (mut affected, mut report) = candidates;
        affected.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if affected.len() > AFFECTED_CAP {
            report.overflow = affected.len() - AFFECTED_CAP;
            affected.truncate(AFFECTED_CAP);
        }
        for (object, _, why) in &affected {
            match *why {
                "newly_relevant" => report.newly_relevant.push(object.clone()),
                "late_partner" => report.late_partner.push(object.clone()),
                _ => report.removed_partner.push(object.clone()),
            }
        }
        let frontier = fingerprint(&(VERSION, project, focus, &revision));
        let overflow = report.overflow;
        let (queued, pending) = self
            .journaled_write(|w| {
                w.domain(|c| {
                    let mut queued = 0;
                    let mut pending = 0;
                    for (object, _, _) in &affected {
                        let (generation, consumed): (i64, i64) = match c
                            .query_row(
                                "SELECT generation,consumed FROM cg2_evolution_sources WHERE project_id=?1 AND object_id=?2",
                                params![project, object],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .optional()?
                        {
                            Some(row) => row,
                            None => continue,
                        };
                        let target = if generation > consumed { generation } else { generation + 1 };
                        let added = c.execute(
                            "INSERT OR IGNORE INTO cg2_discovery_deltas VALUES(?1,?2,?3,?4,'cg2.discovery.2')",
                            params![project, object, frontier, target],
                        )?;
                        if added == 0 {
                            continue;
                        }
                        if generation > consumed {
                            pending += 1; // already queued: coalesce into that run
                        } else {
                            c.execute(
                                "UPDATE cg2_evolution_sources SET generation=generation+1,cause='resumed'
                                 WHERE project_id=?1 AND object_id=?2 AND generation=?3",
                                params![project, object, generation],
                            )?;
                            queued += 1;
                        }
                    }
                    if overflow > 0 {
                        c.execute(
                            "INSERT INTO cg25_reconcile VALUES(?1,1,?2,?3)
                             ON CONFLICT(project_id) DO UPDATE SET requested=1,reason=excluded.reason,updated_at=excluded.updated_at",
                            params![project, format!("affected neighborhood of {focus} exceeded {AFFECTED_CAP}"),
                                time::OffsetDateTime::now_utc().to_string()],
                        )?;
                    }
                    Ok::<_, super::graph_v2_classification::Error>((queued, pending))
                })
            })
            .map_err(super::journal::JournaledError::flatten)?;
        report.queued = queued;
        report.already_pending = pending;
        Ok(report)
    }

    /// Bounded reconciliation: runs the legacy project-wide frontier pass only
    /// when an overflow requested it, then clears the request.
    pub(crate) fn refresh_scoped_reconciliation(&self, project: &str) -> Result<usize> {
        let requested: bool = {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            c.query_row(
                "SELECT requested FROM cg25_reconcile WHERE project_id=?1",
                [project],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some_and(|v| v == 1)
        };
        if !requested {
            return Ok(0);
        }
        let queued = self.refresh_discovery_deltas(project)?;
        let busy_after: bool = {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            c.query_row(
                "SELECT EXISTS(SELECT 1 FROM cg2_evolution_jobs WHERE project_id=?1 AND state='running')",
                [project],
                |r| r.get(0),
            )?
        };
        // The legacy pass only runs at quiescence; clear the request once it did.
        if queued > 0 || !busy_after {
            self.journaled_write(|w| {
                w.domain(|c| {
                    c.execute(
                        "UPDATE cg25_reconcile SET requested=0 WHERE project_id=?1",
                        [project],
                    )?;
                    Ok::<_, super::graph_v2_classification::Error>(())
                })
            })
            .map_err(super::journal::JournaledError::flatten)?;
        }
        Ok(queued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admission_uses_floor_when_bounded_and_relevance_minimum_otherwise() {
        let mut plan = ScopedPlan {
            version: VERSION.into(),
            floor: Some(0.62),
            bounded: true,
            ..Default::default()
        };
        assert_eq!(plan.admission(), 0.62);
        plan.bounded = false;
        assert_eq!(plan.admission(), RELEVANCE_MIN);
        plan.floor = Some(0.2);
        assert_eq!(plan.admission(), 0.2);
        plan.floor = None;
        assert_eq!(plan.admission(), RELEVANCE_MIN);
    }

    #[test]
    fn lexical_overlap_is_a_plain_jaccard() {
        let a = content_tokens("Release notes require approval before publishing");
        let b = content_tokens("Publishing release notes requires approval");
        let j = jaccard(&a, &b);
        assert!(j > 0.3 && j <= 1.0, "{j}");
        assert_eq!(jaccard(&a, &BTreeSet::new()), 0.0);
    }
}
