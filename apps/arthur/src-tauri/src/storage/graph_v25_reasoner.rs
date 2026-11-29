//! CGv2.5 Phase 1c/1d storage: idea-pair ownership, the durable reasoner
//! request ledger, exact-evidence publication and tier assessment.
//!
//! Invariants:
//! - An unordered idea pair (per pair of revisions) has one owner request.
//!   A pair that is claimed or resolved is never dispatched again; only a
//!   definite failure releases it for a later job.
//! - A request is recorded `in_flight` in the same transaction that claims
//!   its pairs, before dispatch. A transport outcome that may have reached
//!   the provider (unknown attempt, timeout) settles as `uncertain`: the
//!   pairs stay claimed and are never resent automatically. In-flight rows
//!   found at startup are converted to `uncertain` the same way.
//! - Publication re-checks the permission generation and that every
//!   endpoint revision is still current, inside the publishing transaction.
//! - Relations and their history are additive (schema 20). CGv2 tables and
//!   historical records are not touched.

use super::capture_store::{now_rfc3339, CaptureStore, StoreError};
use super::graph_v2_claims::{current_source, projection_in};
use super::graph_v2_classification::{Error, Result};
use super::journal::JournaledError;
use crate::graph_v2::claims::{ExtractionStatus, Field};
use crate::graph_v2::classification::{fingerprint, Failure};
use crate::graph_v2::project::ExecutionMode;
use crate::graph_v2::reasoner::{self, Hint, Idea, Partner, Proposal, Reasoner, Request};
use crate::graph_v2::segments::SEGMENTS_VERSION;
use crate::graph_v2::tiers::{self, IndependentVerifier, Tier};
use crate::graph_v2_concurrency::ProviderLimiter;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub(crate) struct ReasonerReport {
    pub requests: usize,
    pub proposals: usize,
    pub published: usize,
    pub by_tier: BTreeMap<String, usize>,
    pub rejections: usize,
    pub unrelated: usize,
    pub unresolved: usize,
    pub owned_elsewhere: usize,
    pub stale: usize,
    pub uncertain: usize,
    pub failed: usize,
    pub verifier_requests: usize,
    pub cancelled: bool,
}

impl ReasonerReport {
    fn fold(&mut self, other: ReasonerReport) {
        self.requests += other.requests;
        self.proposals += other.proposals;
        self.published += other.published;
        for (k, v) in other.by_tier {
            *self.by_tier.entry(k).or_default() += v;
        }
        self.rejections += other.rejections;
        self.unrelated += other.unrelated;
        self.unresolved += other.unresolved;
        self.owned_elsewhere += other.owned_elsewhere;
        self.stale += other.stale;
        self.uncertain += other.uncertain;
        self.failed += other.failed;
        self.verifier_requests += other.verifier_requests;
        self.cancelled |= other.cancelled;
    }
    /// Work remains for a later job (not a terminal "no relation").
    pub fn partial(&self) -> bool {
        self.unresolved > 0 || self.failed > 0 || self.stale > 0 || self.cancelled
    }
}

fn low_high<'a>(
    a: &'a reasoner::Endpoint,
    b: &'a reasoner::Endpoint,
) -> (&'a reasoner::Endpoint, &'a reasoner::Endpoint) {
    if a.object < b.object {
        (a, b)
    } else {
        (b, a)
    }
}

fn endpoint(idea: &Idea) -> reasoner::Endpoint {
    reasoner::Endpoint {
        object: idea.object.clone(),
        revision: idea.revision.clone(),
    }
}

fn permission(
    c: &Connection,
    project: &str,
    mode: ExecutionMode,
    provider: &str,
) -> Result<Option<i64>> {
    if mode == ExecutionMode::Local {
        return Ok(Some(0));
    }
    Ok(c
        .query_row(
            "SELECT generation FROM cg2_verification_permissions WHERE project_id=?1 AND provider=?2 AND enabled=1",
            params![project, provider],
            |r| r.get(0),
        )
        .optional()?)
}

fn current_revision(c: &Connection, project: &str, object: &str) -> Result<Option<String>> {
    Ok(c.query_row(
        "SELECT current_revision_id FROM knowledge_objects WHERE project_id=?1 AND id=?2",
        params![project, object],
        |r| r.get(0),
    )
    .optional()?
    .flatten())
}

/// Pair state for one unordered revision pair.
fn pair_state(
    c: &Connection,
    project: &str,
    a: &reasoner::Endpoint,
    b: &reasoner::Endpoint,
) -> Result<Option<(String, String)>> {
    let (lo, hi) = low_high(a, b);
    Ok(c
        .query_row(
            "SELECT state, owner_request FROM cg25_idea_pairs WHERE project_id=?1 AND low_object=?2 AND low_revision=?3
              AND high_object=?4 AND high_revision=?5",
            params![project, lo.object, lo.revision, hi.object, hi.revision],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// The reasoner operation (capability version) of the request that owns a pair.
fn owner_operation(c: &Connection, owner: &str) -> Result<Option<String>> {
    Ok(c
        .query_row(
            "SELECT operation FROM cg25_reasoner_requests WHERE id=?1",
            params![owner],
            |r| r.get(0),
        )
        .optional()?)
}

/// True when a retired reasoner version resolved the pair or failed to get an
/// answer through validation. Its predicates or checks have since changed, so
/// the pair is judged again once.
pub(super) fn judged_by_retired_version(
    c: &Connection,
    project: &str,
    a: &reasoner::Endpoint,
    b: &reasoner::Endpoint,
) -> Result<bool> {
    let Some((state, owner)) = pair_state(c, project, a, b)? else {
        return Ok(false);
    };
    Ok((state == "resolved" || state == "failed")
        && owner_operation(c, &owner)?.is_some_and(|op| {
            crate::providers::graph_app::RETIRED_REASONERS_V2.contains(&op.as_str())
        }))
}

pub(super) fn retry_feedback(
    c: &Connection,
    project: &str,
    focus: &reasoner::Endpoint,
    other: &reasoner::Endpoint,
) -> Result<Vec<String>> {
    let Some((state, owner)) = pair_state(c, project, focus, other)? else {
        return Ok(Vec::new());
    };
    if state != "failed" {
        return Ok(Vec::new());
    }
    let mut q = c.prepare(
        "SELECT DISTINCT json_extract(rejection.value,'$.reason')
         FROM cg25_reasoner_requests r, json_each(r.response,'$.outcome.rejections') rejection
         WHERE r.id=?1 AND r.state='finished'
           AND json_extract(rejection.value,'$.partner')=CASE WHEN r.focus_object=?2 THEN ?3 ELSE ?2 END
           AND json_type(rejection.value,'$.reason')='text'
         ORDER BY 1 LIMIT 3",
    )?;
    let reasons = q
        .query_map(params![owner, focus.object, other.object], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(reasons)
}

fn set_pair(
    c: &Connection,
    project: &str,
    a: &reasoner::Endpoint,
    b: &reasoner::Endpoint,
    owner: &str,
    state: &str,
) -> Result<()> {
    let (lo, hi) = low_high(a, b);
    c.execute(
        "INSERT INTO cg25_idea_pairs(project_id,low_object,low_revision,high_object,high_revision,owner_request,state)
         VALUES(?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(project_id,low_object,low_revision,high_object,high_revision)
         DO UPDATE SET owner_request=excluded.owner_request, state=excluded.state",
        params![project, lo.object, lo.revision, hi.object, hi.revision, owner, state],
    )?;
    Ok(())
}

pub(crate) fn relation_id(project: &str, p: &Proposal) -> String {
    fingerprint(&(
        "cg25.relation.1",
        project,
        &p.source.object,
        &p.source.revision,
        &p.target.object,
        &p.target.revision,
        reasoner::kind_name(p.kind),
    ))
}

fn direction_text(p: &Proposal) -> &'static str {
    if p.symmetric {
        "symmetric"
    } else {
        "a_to_b"
    }
}

/// Insert or move a relation to `tier`, appending immutable history.
pub(super) fn write_relation(
    c: &Connection,
    project: &str,
    id: &str,
    p: &Proposal,
    tier: &str,
    payload: &serde_json::Value,
) -> Result<bool> {
    let now = now_rfc3339()?;
    let existing: Option<(i64, String)> = c
        .query_row(
            "SELECT version, tier FROM cg25_relations WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let body = serde_json::to_string(payload).map_err(|_| Failure::Malformed)?;
    let version = match existing {
        Some((_, ref t)) if t == tier => return Ok(false),
        // A user decision on this exact revision pair is never overwritten by AI signals.
        Some((_, ref t)) if t == "confirmed" || t == "rejected" => return Ok(false),
        Some((v, _)) => {
            c.execute(
                "UPDATE cg25_relations SET tier=?2, version=?3, payload=?4, updated_at=?5 WHERE id=?1 AND version=?6",
                params![id, tier, v + 1, body, now, v],
            )?;
            v + 1
        }
        None => {
            c.execute(
                "INSERT INTO cg25_relations(id,project_id,source_object,source_revision,target_object,target_revision,kind,direction,tier,version,payload,created_at,updated_at)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,1,?10,?11,?11)",
                params![id, project, p.source.object, p.source.revision, p.target.object, p.target.revision,
                    reasoner::kind_name(p.kind), direction_text(p), tier, body, now],
            )?;
            1
        }
    };
    c.execute(
        "INSERT INTO cg25_relation_history(relation_id,version,tier,payload,at) VALUES(?1,?2,?3,?4,?5)",
        params![id, version, tier, body, now],
    )?;
    Ok(true)
}

impl CaptureStore {
    /// The current revision as a segmented idea, or `None` when the current
    /// projection is not a complete native segmentation.
    pub(crate) fn reasoner_idea(&self, project: &str, object: &str) -> Result<Option<Idea>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let source = current_source(&c, project, object)?;
        let Some(projection) = projection_in(&c, &source)? else {
            return Ok(None);
        };
        if projection.extractor != SEGMENTS_VERSION
            || projection.extraction.status != ExtractionStatus::Complete
        {
            return Ok(None);
        }
        let segments = projection
            .extraction
            .claims
            .iter()
            .filter_map(|claim| claim.anchors.first())
            .filter(|span| span.field == Field::Body)
            .map(|span| (span.start_utf8, span.end_utf8))
            .collect();
        Ok(Some(Idea::from_snapshot(source.snapshot(), segments)))
    }

    /// Process-start recovery: requests that were in flight when the process
    /// ended may have reached the provider, so they become `uncertain` and
    /// their pairs stay claimed (never resent automatically).
    pub(crate) fn recover_reasoner_requests(&self, project: &str) -> Result<usize> {
        self.journaled_write(|w| {
            w.domain(|c| {
                Ok::<_, Error>(c.execute(
                    "UPDATE cg25_reasoner_requests SET state='uncertain' WHERE project_id=?1 AND state='in_flight'",
                    [project],
                )?)
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// Reason about escalated partners of one focus idea. Partners are
    /// batched (at most `MAX_PARTNERS` and `MAX_WIRE_BYTES` per request);
    /// evidence is never mixed between partners.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn reason_about_partners(
        &self,
        project: &str,
        job: &str,
        focus: &str,
        partners: &BTreeMap<String, Vec<Hint>>,
        reasoner: &dyn Reasoner,
        verifier: Option<&dyn IndependentVerifier>,
        stop: &AtomicBool,
        limiter: &ProviderLimiter,
    ) -> Result<ReasonerReport> {
        self.reason_about_partners_batched(
            project,
            job,
            focus,
            partners,
            reasoner,
            verifier,
            stop,
            limiter,
            reasoner::MAX_PARTNERS,
        )
        .await
    }

    /// `max_partners` (1..=MAX_PARTNERS) bounds partners per request.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn reason_about_partners_batched(
        &self,
        project: &str,
        job: &str,
        focus: &str,
        partners: &BTreeMap<String, Vec<Hint>>,
        reasoner: &dyn Reasoner,
        verifier: Option<&dyn IndependentVerifier>,
        stop: &AtomicBool,
        limiter: &ProviderLimiter,
        max_partners: usize,
    ) -> Result<ReasonerReport> {
        let max_partners = max_partners.clamp(1, reasoner::MAX_PARTNERS);
        let mut report = ReasonerReport::default();
        let Some(focus_idea) = self.reasoner_idea(project, focus)? else {
            report.unresolved += partners.len();
            return Ok(report);
        };
        let mut ready = Vec::new();
        for (object, hints) in partners {
            match self.reasoner_idea(project, object)? {
                Some(idea) if idea.object != focus => {
                    let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                    let retry_feedback =
                        retry_feedback(&c, project, &endpoint(&focus_idea), &endpoint(&idea))?;
                    ready.push(Partner {
                        idea,
                        hints: hints.clone(),
                        retry_feedback,
                    });
                }
                _ => report.unresolved += 1,
            }
        }
        // Greedy batches bounded by partner count and wire size.
        let mut batches: Vec<Vec<Partner>> = Vec::new();
        for partner in ready {
            let fits = batches.last().is_some_and(|batch| {
                batch.len() < max_partners && {
                    let mut probe = batch.clone();
                    probe.push(partner.clone());
                    reasoner::wire_input(&Request {
                        id: String::new(),
                        focus: focus_idea.clone(),
                        partners: probe,
                    })
                    .to_string()
                    .len()
                        <= reasoner::MAX_WIRE_BYTES
                }
            });
            if fits {
                batches.last_mut().expect("checked").push(partner);
            } else {
                batches.push(vec![partner]);
            }
        }
        // Batches for one focus run concurrently under the shared limiter.
        let mut tasks = crate::graph_v2_concurrency::TaskSet::default();
        for batch in batches {
            let focus_idea = focus_idea.clone();
            tasks.push(self.reason_batch(
                project, job, focus_idea, batch, reasoner, verifier, stop, limiter,
            ));
        }
        while let Some(result) = tasks.next().await {
            report.fold(result?);
        }
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    async fn reason_batch(
        &self,
        project: &str,
        job: &str,
        focus: Idea,
        batch: Vec<Partner>,
        reasoner: &dyn Reasoner,
        verifier: Option<&dyn IndependentVerifier>,
        stop: &AtomicBool,
        limiter: &ProviderLimiter,
    ) -> Result<ReasonerReport> {
        let mut report = ReasonerReport::default();
        let descriptor = reasoner.descriptor().clone();
        let id = uuid::Uuid::new_v4().to_string();
        let focus_end = endpoint(&focus);
        // Claim pairs and record the request atomically, before dispatch.
        let claimed: Option<(Vec<Partner>, i64)> = self
            .journaled_write(|w| {
                w.domain(|c| {
                    let Some(generation) = permission(c, project, descriptor.mode, &descriptor.provider)? else {
                        return Ok::<_, Error>(None);
                    };
                    let mut owned = Vec::new();
                    for partner in &batch {
                        let other = endpoint(&partner.idea);
                        if current_revision(c, project, &other.object)?.as_deref() != Some(other.revision.as_str())
                            || current_revision(c, project, &focus_end.object)?.as_deref() != Some(focus_end.revision.as_str())
                        {
                            continue;
                        }
                        match pair_state(c, project, &focus_end, &other)? {
                            None => {}
                            Some((state, _)) if state == "failed" => {}
                            Some(_) if judged_by_retired_version(c, project, &focus_end, &other)? => {}
                            Some(_) => continue,
                        }
                        set_pair(c, project, &focus_end, &other, &id, "claimed")?;
                        owned.push(partner.clone());
                    }
                    if owned.is_empty() {
                        return Ok(Some((owned, generation)));
                    }
                    let request = Request { id: id.clone(), focus: focus.clone(), partners: owned.clone() };
                    let bytes = reasoner::wire_input(&request).to_string().len();
                    let reservation = (bytes / 3) as i64 + i64::from(descriptor.max_output_tokens);
                    let partners_json = serde_json::to_string(
                        &owned.iter().map(|p| json!({"object": p.idea.object, "revision": p.idea.revision,
                            "retry_feedback": p.retry_feedback})).collect::<Vec<_>>(),
                    )
                    .map_err(|_| Failure::Malformed)?;
                    c.execute(
                        "INSERT INTO cg25_reasoner_requests(id,project_id,job_id,focus_object,focus_revision,partners,operation,state,permission_generation,reservation,created_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,'in_flight',?8,?9,?10)",
                        params![id, project, job, focus_end.object, focus_end.revision, partners_json,
                            descriptor.capability_version, generation, reservation, now_rfc3339()?],
                    )?;
                    Ok(Some((owned, generation)))
                })
            })
            .map_err(JournaledError::flatten)?;
        let Some((owned, generation)) = claimed else {
            report.failed += batch.len();
            return Ok(report);
        };
        report.owned_elsewhere += batch.len() - owned.len();
        if owned.is_empty() {
            return Ok(report);
        }
        let request = Request {
            id: id.clone(),
            focus: focus.clone(),
            partners: owned.clone(),
        };
        if request.validate().is_err() {
            self.settle(
                project,
                &id,
                &focus_end,
                &owned,
                "finished",
                "failed",
                json!({"failure": "request_invalid"}),
                None,
            )?;
            report.failed += owned.len();
            return Ok(report);
        }
        let _permit = limiter.acquire(&descriptor.provider).await;
        // Zero-poll after the permit: a stop or revoke before dispatch
        // releases the pairs (nothing was sent).
        let revoked = {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            permission(&c, project, descriptor.mode, &descriptor.provider)? != Some(generation)
        };
        if stop.load(Ordering::Relaxed) || revoked {
            self.settle(project, &id, &focus_end, &owned, "finished", "failed",
                json!({"failure": if revoked { "permission_revoked" } else { "cancelled" }, "dispatched": false}), None)?;
            report.cancelled |= !revoked;
            report.failed += usize::from(revoked) * owned.len();
            return Ok(report);
        }
        report.requests += 1;
        let response = reasoner.reason(&request).await;
        let accounting =
            |i: Option<u64>, o: Option<u64>| json!({"input_tokens": i, "output_tokens": o});
        let completion = match response {
            Err(f) if matches!(f.reason, Failure::UnknownAttempt | Failure::Timeout) => {
                self.settle(
                    project,
                    &id,
                    &focus_end,
                    &owned,
                    "uncertain",
                    "claimed",
                    json!({"failure": f.reason}),
                    Some(accounting(f.input_tokens, f.output_tokens)),
                )?;
                report.uncertain += owned.len();
                return Ok(report);
            }
            Err(f) => {
                self.settle(
                    project,
                    &id,
                    &focus_end,
                    &owned,
                    "finished",
                    "failed",
                    json!({"failure": f.reason}),
                    Some(accounting(f.input_tokens, f.output_tokens)),
                )?;
                report.failed += owned.len();
                return Ok(report);
            }
            Ok(c) => c,
        };
        let usage = Some(accounting(
            completion.input_tokens,
            completion.output_tokens,
        ));
        let contract = reasoner.contract();
        let wire = reasoner::decode(&completion.bytes);
        let outcome = match wire
            .as_ref()
            .map_err(|e| *e)
            .and_then(|w| reasoner::validate_with(contract, &request, w))
        {
            Ok(o) => o,
            Err(e) => {
                self.settle(
                    project,
                    &id,
                    &focus_end,
                    &owned,
                    "finished",
                    "failed",
                    json!({"failure": format!("{e:?}")}),
                    usage,
                )?;
                report.failed += owned.len();
                return Ok(report);
            }
        };
        report.proposals += outcome.proposals.len();
        report.rejections += outcome.rejections.len();
        report.unrelated += outcome.unrelated.len();
        // Optional independent verification of agreed candidates (high-impact
        // kinds need it to leave Possible). Runs before publication so the
        // publishing transaction stays short.
        let hints_of = |object: &str| {
            owned
                .iter()
                .find(|p| p.idea.object == object)
                .map(|p| p.hints.as_slice())
                .unwrap_or(&[])
        };
        let idea_of = |object: &str| {
            if object == focus.object {
                Some(&focus)
            } else {
                owned.iter().map(|p| &p.idea).find(|i| i.object == object)
            }
        };
        let mut assessed = Vec::new();
        for p in &outcome.proposals {
            let partner = if p.source.object == focus.object {
                &p.target.object
            } else {
                &p.source.object
            };
            let (_, first) = tiers::assess(p, &focus.object, hints_of(partner), None);
            let mut verdict = None;
            if let (Some(v), true) = (verifier, tiers::wants_verifier(p, &first)) {
                if let (Some(s), Some(t)) = (idea_of(&p.source.object), idea_of(&p.target.object)) {
                    let _vp = limiter.acquire(&v.descriptor().provider).await;
                    if !stop.load(Ordering::Relaxed) {
                        report.verifier_requests += 1;
                        verdict = v.verify(p, s, t).await.ok();
                    }
                }
            }
            let (tier, agreement) = tiers::assess(p, &focus.object, hints_of(partner), verdict);
            assessed.push((p.clone(), tier, agreement));
        }
        // Publish: permission and every endpoint revision re-checked here.
        let published = self
            .journaled_write(|w| {
                w.domain(|c| {
                    let mut published = Vec::new();
                    let mut stale = BTreeSet::new();
                    let fresh = permission(c, project, descriptor.mode, &descriptor.provider)? == Some(generation);
                    for (p, tier, agreement) in &assessed {
                        let current = [&p.source, &p.target].into_iter().all(|e| {
                            current_revision(c, project, &e.object).ok().flatten().as_deref() == Some(e.revision.as_str())
                        });
                        if !fresh || !current {
                            stale.insert(if p.source.object == focus.object { p.target.object.clone() } else { p.source.object.clone() });
                            continue;
                        }
                        let rid = relation_id(project, p);
                        let payload = json!({"version": contract.version(), "request": id,
                            "operation": descriptor.capability_version, "proposal": p, "agreement": agreement});
                        write_relation(c, project, &rid, p, tier.as_str(), &payload)?;
                        published.push(*tier);
                    }
                    let answered: BTreeSet<&String> = outcome.unrelated.iter()
                        .chain(outcome.proposals.iter().flat_map(|p| [&p.source.object, &p.target.object]))
                        .collect();
                    for partner in &owned {
                        let other = endpoint(&partner.idea);
                        let state = if stale.contains(&other.object) || !answered.contains(&other.object) { "failed" } else { "resolved" };
                        set_pair(c, project, &focus_end, &other, &id, state)?;
                    }
                    c.execute(
                        "UPDATE cg25_reasoner_requests SET state='finished', response=?2, accounting=?3 WHERE id=?1 AND state='in_flight'",
                        // The decoded model answer is kept with the validated
                        // outcome so semantic failures can be reconstructed.
                        params![id, serde_json::to_string(&json!({"outcome": &outcome, "contract": contract.version(),
                            "wire": wire.as_ref().ok()})).map_err(|_| Failure::Malformed)?,
                            usage.as_ref().map(|u| u.to_string())],
                    )?;
                    Ok::<_, Error>((published, stale.len()))
                })
            })
            .map_err(JournaledError::flatten)?;
        report.published += published.0.len();
        report.stale += published.1;
        for tier in published.0 {
            *report.by_tier.entry(tier.as_str().into()).or_default() += 1;
        }
        report.unresolved += outcome.unresolved.len();
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn settle(
        &self,
        project: &str,
        id: &str,
        focus: &reasoner::Endpoint,
        owned: &[Partner],
        state: &str,
        pair_state: &str,
        response: serde_json::Value,
        accounting: Option<serde_json::Value>,
    ) -> Result<()> {
        self.journaled_write(|w| {
            w.domain(|c| {
                for partner in owned {
                    set_pair(c, project, focus, &endpoint(&partner.idea), id, pair_state)?;
                }
                c.execute(
                    "UPDATE cg25_reasoner_requests SET state=?2, response=?3, accounting=?4 WHERE id=?1 AND state='in_flight'",
                    params![id, state, response.to_string(), accounting.as_ref().map(|a| a.to_string())],
                )?;
                Ok::<_, Error>(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// Explicit user decision. `accept` moves a current Possible or Agreed
    /// relation to Confirmed; otherwise it is Rejected. Bound to the exact
    /// revision pair: a later revision creates a new relation that needs a
    /// new decision.
    pub(crate) fn decide_cg25_relation(
        &self,
        project: &str,
        id: &str,
        accept: bool,
    ) -> Result<String> {
        self.journaled_write(|w| {
            w.domain(|c| {
                let row: Option<(i64, String, String)> = c
                    .query_row(
                        "SELECT r.version, r.tier, r.payload FROM cg25_relations r WHERE r.id=?1 AND r.project_id=?2
                          AND EXISTS(SELECT 1 FROM knowledge_objects o WHERE o.id=r.source_object AND o.current_revision_id=r.source_revision)
                          AND EXISTS(SELECT 1 FROM knowledge_objects o WHERE o.id=r.target_object AND o.current_revision_id=r.target_revision)",
                        params![id, project],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?;
                let Some((version, tier, payload)) = row else {
                    return Err(Failure::Stale.into());
                };
                if !matches!(tier.as_str(), "possible" | "agreed") {
                    return Err(Failure::Stale.into());
                }
                let next = if accept { "confirmed" } else { "rejected" };
                let mut value: serde_json::Value = serde_json::from_str(&payload).map_err(|_| Failure::Malformed)?;
                value["decision"] = json!({"by": "user", "accept": accept, "from_tier": tier, "at": now_rfc3339()?});
                let body = value.to_string();
                let now = now_rfc3339()?;
                c.execute(
                    "UPDATE cg25_relations SET tier=?2, version=?3, payload=?4, updated_at=?5 WHERE id=?1 AND version=?6",
                    params![id, next, version + 1, body, now, version],
                )?;
                c.execute(
                    "INSERT INTO cg25_relation_history(relation_id,version,tier,payload,at) VALUES(?1,?2,?3,?4,?5)",
                    params![id, version + 1, next, body, now],
                )?;
                Ok::<_, Error>(next.to_string())
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// Mark relations whose endpoint revision is no longer current as stale
    /// (with history). Called after a source revision changes.
    pub(crate) fn stale_cg25_relations(&self, project: &str) -> Result<usize> {
        self.journaled_write(|w| {
            w.domain(|c| {
                let mut q = c.prepare(
                    "SELECT r.id, r.version, r.payload FROM cg25_relations r
                     WHERE r.project_id=?1 AND r.tier NOT IN ('stale','rejected') AND (
                       NOT EXISTS(SELECT 1 FROM knowledge_objects o WHERE o.id=r.source_object AND o.project_id=r.project_id AND o.current_revision_id=r.source_revision)
                    OR NOT EXISTS(SELECT 1 FROM knowledge_objects o WHERE o.id=r.target_object AND o.project_id=r.project_id AND o.current_revision_id=r.target_revision))",
                )?;
                let rows: Vec<(String, i64, String)> = q
                    .query_map([project], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<std::result::Result<_, _>>()?;
                let now = now_rfc3339()?;
                for (id, version, payload) in &rows {
                    c.execute(
                        "UPDATE cg25_relations SET tier='stale', version=?2, updated_at=?3 WHERE id=?1 AND version=?4",
                        params![id, version + 1, now, version],
                    )?;
                    c.execute(
                        "INSERT INTO cg25_relation_history(relation_id,version,tier,payload,at) VALUES(?1,?2,'stale',?3,?4)",
                        params![id, version + 1, payload, now],
                    )?;
                }
                Ok::<_, Error>(rows.len())
            })
        })
        .map_err(JournaledError::flatten)
    }
}

pub(crate) const RELATED_PER_IDEA: usize = 5;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct RelatedEdge {
    pub a: String,
    pub b: String,
    pub similarity: f64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ViewEnd {
    pub object: String,
    pub revision: String,
    pub title: String,
    pub quotes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ViewRelation {
    pub id: String,
    pub kind: String,
    pub direction: String,
    pub tier: String,
    pub version: i64,
    pub source: ViewEnd,
    pub target: ViewEnd,
    pub agreement: serde_json::Value,
    pub competing: serde_json::Value,
    pub uncertainty: serde_json::Value,
}

/// CGv2.5 read projection. `related` needs no AI (object vectors only), so
/// it is available as soon as an idea is indexed. `relations` are the
/// current tiered typed relations; every one of the seven kinds is shown,
/// with its evidence quotes and any Drex disagreement.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct View {
    pub version: &'static str,
    pub kinds: [&'static str; 7],
    pub tiers: [&'static str; 4],
    pub related: Vec<RelatedEdge>,
    pub relations: Vec<ViewRelation>,
}

impl CaptureStore {
    pub(crate) fn cg25_view(&self, project: &str) -> Result<View> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut q =
            c.prepare("SELECT id, title FROM knowledge_objects WHERE project_id=?1 ORDER BY seq")?;
        let objects: Vec<(String, String)> = q
            .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let titles: BTreeMap<&str, &str> = objects
            .iter()
            .map(|(o, t)| (o.as_str(), t.as_str()))
            .collect();
        let vectors: Vec<(String, Vec<f32>)> = objects
            .iter()
            .filter_map(|(o, _)| {
                super::graph_v2_index::object_vector(&c, project, o)
                    .ok()
                    .flatten()
                    .map(|v| (o.clone(), v))
            })
            .collect();
        let mut related = BTreeMap::new();
        for (i, (a, va)) in vectors.iter().enumerate() {
            let mut near: Vec<(f64, &String)> = vectors
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, (b, vb))| {
                    (
                        super::graph_v2_index::max_cosine(
                            std::slice::from_ref(va),
                            std::slice::from_ref(vb),
                        ),
                        b,
                    )
                })
                .filter(|(s, _)| *s >= super::graph_v25_scoped::RELEVANCE_MIN)
                .collect();
            near.sort_by(|x, y| y.0.total_cmp(&x.0));
            for (s, b) in near.into_iter().take(RELATED_PER_IDEA) {
                let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                related.insert((lo.clone(), hi.clone()), (s * 1000.0).round() / 1000.0);
            }
        }
        let mut q = c.prepare(
            "SELECT id, kind, direction, tier, version, payload FROM cg25_relations
             WHERE project_id=?1 AND tier NOT IN ('stale','rejected') ORDER BY created_at, id",
        )?;
        let rows: Vec<(String, String, String, String, i64, String)> = q
            .query_map([project], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let relations = rows
            .into_iter()
            .filter_map(|(id, kind, direction, tier, version, payload)| {
                let v: serde_json::Value = serde_json::from_str(&payload).ok()?;
                let p = &v["proposal"];
                let end = |side: &str| {
                    let object = p[side]["object"].as_str().unwrap_or_default().to_string();
                    ViewEnd {
                        title: titles
                            .get(object.as_str())
                            .copied()
                            .unwrap_or_default()
                            .to_string(),
                        revision: p[side]["revision"].as_str().unwrap_or_default().to_string(),
                        quotes: p[format!("{side}_spans")]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|s| s["quote"].as_str().map(str::to_string))
                            .collect(),
                        object,
                    }
                };
                Some(ViewRelation {
                    id,
                    kind,
                    direction,
                    tier,
                    version,
                    source: end("source"),
                    target: end("target"),
                    agreement: v["agreement"].clone(),
                    competing: json!({"kind": p["competing_kind"], "why": p["competing_why"]}),
                    uncertainty: p["uncertainty"].clone(),
                })
            })
            .collect();
        Ok(View {
            version: crate::graph_v2::tiers::TIERS_VERSION,
            kinds: [
                "duplicates",
                "extends",
                "depends_on",
                "contradicts",
                "derived_from",
                "supersedes",
                "supports",
            ],
            tiers: [
                Tier::Related.as_str(),
                Tier::Possible.as_str(),
                Tier::Agreed.as_str(),
                Tier::Confirmed.as_str(),
            ],
            related: related
                .into_iter()
                .map(|((a, b), similarity)| RelatedEdge { a, b, similarity })
                .collect(),
            relations,
        })
    }
}
