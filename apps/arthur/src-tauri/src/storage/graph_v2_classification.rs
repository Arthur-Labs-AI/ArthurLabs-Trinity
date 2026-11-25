//! Durable P3 state on CaptureStore's one transaction boundary.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::graph_v2::classification::*;
use crate::graph_v2::decision::Pair;
use crate::graph_v2::retrieval::{Discovery, Endpoint};

use super::capture_store::{CaptureStore, StoreError};
use super::graph_v2_claims::{current_source, projection_in, ProjectionError};
use super::journal::JournaledError;
use super::project_store::{open_project_in, ProjectError};

#[derive(Debug)]
pub(crate) enum Error {
    Domain(Failure),
    Storage(StoreError),
    Project(ProjectError),
    Projection(ProjectionError),
}
impl From<Failure> for Error {
    fn from(e: Failure) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for Error {
    fn from(e: StoreError) -> Self {
        Self::Storage(e)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e.into())
    }
}
impl From<ProjectError> for Error {
    fn from(e: ProjectError) -> Self {
        Self::Project(e)
    }
}
impl From<ProjectionError> for Error {
    fn from(e: ProjectionError) -> Self {
        Self::Projection(e)
    }
}
pub(crate) type Result<T> = std::result::Result<T, Error>;
pub(super) fn encode<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| Failure::Malformed.into())
}
pub(super) fn decode<T: serde::de::DeserializeOwned>(value: &str) -> Result<T> {
    serde_json::from_str(value).map_err(|_| Failure::Malformed.into())
}

fn generation(c: &Connection, object: &str) -> Result<i64> {
    Ok(c.query_row(
        "SELECT COALESCE(g.generation,0) FROM knowledge_objects o
        LEFT JOIN cg2_membership_generation g ON g.object_id=o.id WHERE o.id=?1",
        [object],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(Failure::Stale)?)
}
fn source(c: &Connection, project: &str, end: &Endpoint) -> Result<ClaimSource> {
    let id = end.claim.as_ref().ok_or(Failure::InvalidSource)?;
    let input = current_source(c, project, &end.object)?;
    let snapshot = input.snapshot().clone();
    if snapshot.key.revision.0 != end.revision {
        return Err(Failure::Stale.into());
    }
    let projection = projection_in(c, &input)?.ok_or(Failure::InvalidSource)?;
    let claim = projection
        .extraction
        .claims
        .iter()
        .find(|claim| &claim.id.0 == id)
        .cloned()
        .ok_or(Failure::Stale)?;
    Ok(ClaimSource {
        snapshot,
        publication: fingerprint(&projection.extraction),
        extraction: projection.extraction,
        claim,
        generation: generation(c, &end.object)?,
    })
}
pub(super) fn current(c: &Connection, input: &Input) -> Result<()> {
    input.validate()?;
    let project = &input.a.snapshot.key.project.0;
    if open_project_in(c, project)?.updated_at != input.project_epoch {
        return Err(Failure::Stale.into());
    }
    for side in [&input.a, &input.b] {
        let end = Endpoint {
            object: side.snapshot.key.object.0.clone(),
            revision: side.snapshot.key.revision.0.clone(),
            claim: Some(side.claim.id.0.clone()),
        };
        let actual = source(c, project, &end)?;
        if actual.generation != side.generation
            || actual.publication != side.publication
            || fingerprint(&actual.snapshot) != fingerprint(&side.snapshot)
        {
            return Err(Failure::Stale.into());
        }
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub logical_id: String,
    pub project: String,
    pub pipeline: String,
    pub policy: Policy,
    pub one: Descriptor,
    pub two: Descriptor,
    pub candidates: Vec<String>,
    pub coverage: Coverage,
}
pub(crate) struct Work {
    pub request: Request,
    pub reservation: u64,
    pub token_reservation: u64,
    pub permission_generation: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Accounting {
    pub request_id: String,
    pub stage: Stage,
    pub candidates: Vec<String>,
    /// Cost is always a configured-rate estimate, never an invoice measurement.
    pub cost_basis: String,
    pub reported_model: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub charged_microusd: u64,
    /// True when usage is unknown and the full reservation remains charged.
    pub estimated: bool,
    pub failure: Option<Failure>,
}
#[derive(Debug, Serialize)]
pub(crate) struct RunReport {
    pub run_id: String,
    pub observations: Vec<Observation>,
    pub coverage: Coverage,
    pub partial: bool,
    pub requests: u32,
    pub budget_charged_microusd: u64,
    pub reserved_tokens: u64,
    pub accounting: Vec<Accounting>,
}
fn permission(
    c: &Connection,
    project: &str,
    descriptor: &Descriptor,
    stage: &Stage,
) -> Result<i64> {
    if descriptor.mode == crate::graph_v2::project::ExecutionMode::Local {
        return Ok(0);
    }
    let row:Option<(bool,i64)>=c.query_row(
        "SELECT enabled,generation FROM cg2_semantic_permissions WHERE project_id=?1 AND provider=?2 AND stage=?3",
        params![project,descriptor.provider,stage.name()],|row|Ok((row.get(0)?,row.get(1)?))).optional()?;
    match row {
        Some((true, generation)) => Ok(generation),
        _ => Err(Failure::Permission.into()),
    }
}
/// Whether a stage may still dispatch for this observation.
///
/// S2 runs for an escalated S1 answer, or as an explicit recovery when S1
/// produced no answer. A recovery is a separate S2 request under S2's own
/// permission generation and reservation, recorded with the durable
/// `provider_failure` route; the S1 request itself is never resent, so an
/// unknown, timed-out or cancelled S1 attempt is not duplicated.
///
/// S2 never runs when S1 ended in a state that withdraws authorization for
/// further spending on the candidate: revoked permission, stale or invalid
/// source, exhausted budget, a cost overrun, or an explicit user cancellation
/// (no automatic recovery spending after the person pressed Cancel).
pub(crate) fn pending_for(stage: &Stage, observation: &Observation) -> bool {
    match stage {
        Stage::One => observation.one.is_none() && observation.two.is_none(),
        Stage::Two => {
            observation.two.is_none()
                && match &observation.one {
                    Some(_) => observation
                        .route
                        .as_ref()
                        .is_some_and(|r| !r.reasons.is_empty()),
                    None => !observation.failure.is_some_and(|failure| {
                        matches!(
                            failure,
                            Failure::Permission
                                | Failure::Stale
                                | Failure::InvalidSource
                                | Failure::Budget
                                | Failure::CostOverrun
                                | Failure::Cancelled
                        )
                    }),
                }
        }
    }
}
pub(super) fn observation_permissions(
    c: &Connection,
    run: &str,
    manifest: &Manifest,
    observation: &Observation,
) -> Result<bool> {
    for (stage, descriptor) in [(&Stage::One, &manifest.one), (&Stage::Two, &manifest.two)] {
        let exists = if *stage == Stage::One {
            observation.one.is_some()
        } else {
            observation.two.is_some()
        };
        if exists && descriptor.mode == crate::graph_v2::project::ExecutionMode::Cloud {
            let generation:Option<i64>=c.query_row("SELECT r.permission_generation FROM cg2_semantic_attempts a
                        JOIN cg2_semantic_requests r ON r.id=a.request_id WHERE a.run_id=?1 AND a.candidate_id=?2 AND a.stage=?3",
                        params![run,observation.input.pair.id,stage.name()],|row|row.get(0)).optional()?;
            if generation.is_none()
                || permission(c, &manifest.project, descriptor, stage).ok() != generation
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub(super) fn observation(c: &Connection, run: &str, id: &str) -> Result<Observation> {
    let payload: String = c.query_row(
        "SELECT payload FROM cg2_semantic_observations WHERE run_id=?1 AND candidate_id=?2",
        params![run, id],
        |r| r.get(0),
    )?;
    decode(&payload)
}
fn save(c: &Connection, run: &str, observation: &Observation) -> Result<()> {
    c.execute(
        "UPDATE cg2_semantic_observations SET payload=?3 WHERE run_id=?1 AND candidate_id=?2",
        params![run, observation.input.pair.id, encode(observation)?],
    )?;
    Ok(())
}

impl CaptureStore {
    pub(crate) fn set_semantic_permission(
        &self,
        project: &str,
        provider: &str,
        stage: &Stage,
        enabled: bool,
    ) -> Result<()> {
        if provider.is_empty() || provider.len() > 160 {
            return Err(Failure::Permission.into());
        }
        self.journaled_write(|writer|writer.domain(|c| {
            open_project_in(c,project)?;
            c.execute("INSERT INTO cg2_semantic_permissions(project_id,provider,stage,enabled,generation) VALUES(?1,?2,?3,?4,1)
                ON CONFLICT(project_id,provider,stage) DO UPDATE SET enabled=excluded.enabled,generation=generation+1",
                params![project,provider,stage.name(),enabled])?;
            Ok(())
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn classification_inputs(
        &self,
        discovery: &Discovery,
        policy: &str,
    ) -> Result<Vec<Input>> {
        let stamp = discovery.stamp.as_ref().ok_or(Failure::InvalidSource)?;
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        if open_project_in(&c, &stamp.project)?.updated_at != stamp.epoch {
            return Err(Failure::Stale.into());
        }
        let coverage = Coverage {
            partial_budget: discovery.partial_budget,
            partial_claims: discovery.partial_claims,
            missing_vectors: discovery.missing_vectors,
            graph_truncated: discovery.graph_truncated,
            object_only_pairs: discovery
                .candidates
                .iter()
                .filter(|candidate| {
                    candidate.pair.focus.claim.is_none() || candidate.pair.other.claim.is_none()
                })
                .count(),
        };
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for candidate in &discovery.candidates {
            if candidate.pair.focus.claim.is_none() || candidate.pair.other.claim.is_none() {
                continue;
            }
            if result.len() >= 128 {
                return Err(Failure::Budget.into());
            }
            let a = source(&c, &stamp.project, &candidate.pair.focus)?;
            let b = source(&c, &stamp.project, &candidate.pair.other)?;
            for side in [&a, &b] {
                let marked = stamp
                    .objects
                    .get(&side.snapshot.key.object.0)
                    .ok_or(Failure::InvalidSource)?;
                if marked
                    != &(
                        side.snapshot.key.revision.0.clone(),
                        side.generation,
                        Some(side.publication.clone()),
                    )
                {
                    return Err(Failure::Stale.into());
                }
            }
            let mut pair = Pair {
                id: String::new(),
                a: a.claim.id.clone(),
                b: b.claim.id.clone(),
                a_revision: a.snapshot.key.revision.clone(),
                b_revision: b.snapshot.key.revision.clone(),
            };
            pair.id = fingerprint(&(
                &stamp.project,
                &pair.a,
                &pair.b,
                &pair.a_revision,
                &pair.b_revision,
                a.generation,
                b.generation,
            ));
            let input = Input {
                pair,
                a,
                b,
                channels: candidate.channels.clone(),
                coverage: coverage.clone(),
                ontology_version: crate::graph_v2::ONTOLOGY_VERSION.into(),
                pipeline_version: PIPELINE.into(),
                policy_version: policy.into(),
                project_epoch: stamp.epoch.clone(),
            };
            input.validate()?;
            if seen.insert(input.pair.id.clone()) {
                result.push(input);
            }
        }
        Ok(result)
    }

    #[cfg(all(test, unix))]
    pub(crate) fn diagnostic_claim_sources(
        &self,
        project: &str,
        object: &str,
    ) -> Result<Vec<ClaimSource>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let input = current_source(&c, project, object)?;
        let Some(projection) = projection_in(&c, &input)? else {
            return Ok(vec![]);
        };
        let snapshot = input.snapshot();
        let generation = generation(&c, object)?;
        let publication = fingerprint(&projection.extraction);
        Ok(projection
            .extraction
            .claims
            .iter()
            .map(|claim| ClaimSource {
                snapshot: snapshot.clone(),
                publication: publication.clone(),
                extraction: projection.extraction.clone(),
                claim: claim.clone(),
                generation,
            })
            .collect())
    }

    /// Pair-stage evaluation with preselected objects. Only current, complete
    /// native projections are eligible. This path does not measure retrieval.
    #[cfg(all(test, unix))]
    pub(crate) fn selected_graph_inputs(
        &self,
        project: &str,
        a: &str,
        b: &str,
        limit: usize,
        policy: &str,
    ) -> Result<(usize, Vec<Input>)> {
        use crate::graph_v2::{claims::ExtractionStatus, retrieval};
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let epoch = open_project_in(&c, project)?.updated_at;
        let mut objects = BTreeMap::new();
        let mut sides = Vec::new();
        for object in [a, b] {
            let source = current_source(&c, project, object)?;
            let revision = source.snapshot().key.revision.0.clone();
            let Some(projection) = projection_in(&c, &source)? else {
                return Ok((0, vec![]));
            };
            if projection.extraction.status != ExtractionStatus::Complete {
                return Ok((0, vec![]));
            }
            objects.insert(
                object.to_owned(),
                (
                    revision.clone(),
                    generation(&c, object)?,
                    Some(fingerprint(&projection.extraction)),
                ),
            );
            sides.push(
                projection
                    .extraction
                    .claims
                    .into_iter()
                    .map(|claim| Endpoint {
                        object: object.to_owned(),
                        revision: revision.clone(),
                        claim: Some(claim.id.0),
                    })
                    .collect::<Vec<_>>(),
            );
        }
        drop(c);
        let total = sides[0].len() * sides[1].len();
        let candidates = sides[0]
            .iter()
            .flat_map(|focus| {
                sides[1].iter().map(move |other| retrieval::Candidate {
                    pair: retrieval::Pair {
                        focus: focus.clone(),
                        other: other.clone(),
                    },
                    channels: BTreeMap::from([(retrieval::Channel::Exhaustive, 1)]),
                    score: 1.0,
                })
            })
            .take(limit)
            .collect();
        let selection = Discovery {
            diagnostics: serde_json::Value::Null,
            stamp: Some(retrieval::DiscoveryStamp {
                project: project.into(),
                epoch,
                objects,
            }),
            candidates,
            channel_hits: BTreeMap::new(),
            ranked_pairs: total,
            initial_budget: limit,
            final_budget: limit,
            partial_budget: total > limit,
            partial_claims: false,
            missing_vectors: 0,
            objects: 2,
            graph_truncated: false,
        };
        Ok((total, self.classification_inputs(&selection, policy)?))
    }

    // Persists one durable run header; the arguments mirror its columns.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin_semantic_run(
        &self,
        logical_id: &str,
        project: &str,
        inputs: &[Input],
        coverage: Coverage,
        policy: &Policy,
        one: &Descriptor,
        two: &Descriptor,
    ) -> Result<String> {
        if logical_id.is_empty()
            || logical_id.len() > 128
            || !policy.valid()
            || !one.valid()
            || !two.valid()
            || !two.reasoning
            || one.key() == two.key()
            || one.provider == two.provider && one.model == two.model
            || inputs.len() > 128
        {
            return Err(Failure::Malformed.into());
        }
        for input in inputs {
            input.validate()?;
            if input.a.snapshot.key.project.0 != project
                || input.policy_version != policy.version
                || input.coverage != coverage
            {
                return Err(Failure::InvalidSource.into());
            }
        }
        let manifest = Manifest {
            logical_id: logical_id.into(),
            project: project.into(),
            pipeline: PIPELINE.into(),
            policy: policy.clone(),
            one: one.clone(),
            two: two.clone(),
            candidates: inputs.iter().map(fingerprint).collect(),
            coverage,
        };
        let id = fingerprint(&manifest);
        let encoded = encode(&manifest)?;
        if encoded.len() > 262144 || encode(&inputs)?.len() > 4 * 1024 * 1024 {
            return Err(Failure::Budget.into());
        }
        self.journaled_write(|writer|writer.domain(|c| {
            open_project_in(c,project)?;
            for input in inputs {current(c,input)?;}
            c.execute("INSERT OR IGNORE INTO cg2_semantic_runs(id,project_id,manifest) VALUES(?1,?2,?3)",params![id,project,encoded])?;
            for input in inputs {
                let observation=Observation{input:input.clone(),one:None,two:None,effective:None,route:None,failure:None,awaiting_verification:false};
                c.execute("INSERT OR IGNORE INTO cg2_semantic_observations(run_id,candidate_id,payload) VALUES(?1,?2,?3)",params![id,input.pair.id,encode(&observation)?])?;
            }
            Ok(id.clone())
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn semantic_manifest(&self, run: &str) -> Result<Manifest> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let encoded: String = c.query_row(
            "SELECT manifest FROM cg2_semantic_runs WHERE id=?1",
            [run],
            |r| r.get(0),
        )?;
        decode(&encoded)
    }

    pub(crate) fn check_semantic_work(
        &self,
        run: &str,
        work: &Work,
        descriptor: &Descriptor,
    ) -> Result<()> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let project: String = c.query_row(
            "SELECT project_id FROM cg2_semantic_runs WHERE id=?1",
            [run],
            |r| r.get(0),
        )?;
        if permission(&c, &project, descriptor, &work.request.stage)? != work.permission_generation
        {
            return Err(Failure::Permission.into());
        }
        for input in &work.request.inputs {
            current(&c, input)?;
        }
        Ok(())
    }

    /// Reserve once before request dispatch. A crash or concurrent caller that
    /// finds an in-flight request never resends it automatically.
    pub(crate) fn reserve_semantic_work(
        &self,
        run: &str,
        stage: &Stage,
        descriptor: &Descriptor,
    ) -> Result<Option<Work>> {
        self.reserve_semantic_work_excluding(
            run,
            stage,
            descriptor,
            &std::collections::BTreeSet::new(),
        )
    }

    /// `in_flight` names requests this executor has dispatched and not yet
    /// settled. Their candidates are skipped without being marked unknown.
    /// Any other unsettled attempt, including one left by a crash, is still an
    /// `UnknownAttempt` and is never resent automatically.
    pub(crate) fn reserve_semantic_work_excluding(
        &self,
        run: &str,
        stage: &Stage,
        descriptor: &Descriptor,
        in_flight: &std::collections::BTreeSet<String>,
    ) -> Result<Option<Work>> {
        self.reserve_semantic_work_streaming(run, stage, descriptor, in_flight, false)
    }

    /// With `require_s1`, S2 skips candidates whose S1 has not produced an
    /// answer or a recorded failure yet, so streaming S2 never runs ahead of S1.
    pub(crate) fn reserve_semantic_work_streaming(
        &self,
        run: &str,
        stage: &Stage,
        descriptor: &Descriptor,
        in_flight: &std::collections::BTreeSet<String>,
        require_s1: bool,
    ) -> Result<Option<Work>> {
        let manifest = self.semantic_manifest(run)?;
        let expected = match stage {
            Stage::One => &manifest.one,
            Stage::Two => &manifest.two,
        };
        if descriptor != expected {
            return Err(Failure::Malformed.into());
        }
        self.journaled_write(|writer|writer.domain(|c| {
            open_project_in(c,&manifest.project)?;
            let generation=permission(c,&manifest.project,descriptor,stage)?;
            let overrun:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_semantic_requests WHERE run_id=?1 AND json_extract(accounting,'$.failure')='cost_overrun') OR EXISTS(SELECT 1 FROM cg2_verification_attempts WHERE run_id=?1 AND state='overrun')",[run],|row|row.get(0))?;
            if overrun {return Err(Failure::Budget.into());}
            // Prefilter in SQLite so a reservation decodes only rows that may
            // still be pending for this stage. `pending_for` remains the
            // authoritative check; this only avoids O(N) decoding per request.
            let prefilter=match stage {
                Stage::One=>"SELECT payload FROM cg2_semantic_observations WHERE run_id=?1
                    AND json_extract(payload,'$.one') IS NULL AND json_extract(payload,'$.two') IS NULL ORDER BY candidate_id",
                Stage::Two=>"SELECT payload FROM cg2_semantic_observations WHERE run_id=?1
                    AND json_extract(payload,'$.two') IS NULL
                    AND (json_extract(payload,'$.one') IS NULL OR coalesce(json_array_length(payload,'$.route.reasons'),0)>0)
                    ORDER BY candidate_id",
            };
            let mut query=c.prepare(prefilter)?;
            let observations=query.query_map([run],|row|row.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let mut selected=Vec::new();
            let mut attempt=0i64;
            let mut request = Request {
                // The final SHA-256 ID has the same serialized length.
                id: "0".repeat(64), stage: stage.clone(), inputs: Vec::new(),
                prior: Vec::new(), reasons: Vec::new(),
            };
            let fits = |request: &Request| -> Result<bool> {
                if descriptor == &crate::providers::graph_drex::descriptor() {
                    return match crate::providers::graph_drex::body(request, descriptor) {
                        Ok(_) => Ok(true),
                        Err(Failure::Budget) => Ok(false),
                        Err(error) => Err(error.into()),
                    };
                }
                if descriptor == &crate::providers::graph_app::system_two_descriptor() || crate::providers::graph_app::exact_muse(descriptor) {
                    return match crate::providers::graph_app::system_two_body(descriptor, request) {
                        Ok(_) => Ok(true),
                        Err(Failure::Budget) => Ok(false),
                        Err(error) => Err(error.into()),
                    };
                }
                Ok(request_size(request)? <= descriptor.max_input_bytes)
            };
            for payload in observations {
                let mut observation:Observation=decode(&payload)?;
                current(c,&observation.input)?;
                let eligible=pending_for(stage,&observation);
                if !eligible {continue;}
                if require_s1 && *stage==Stage::Two && observation.one.is_none() && observation.failure.is_none() {continue;}
                let previous:Option<(String,String,i64)>=c.query_row(
                    "SELECT r.id,r.state,r.attempt FROM cg2_semantic_attempts a JOIN cg2_semantic_requests r ON r.id=a.request_id
                     WHERE a.run_id=?1 AND a.candidate_id=?2 AND a.stage=?3",params![run,observation.input.pair.id,stage.name()],
                    |row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional()?;
                if let Some((ref request_id,ref state,_))=previous {
                    if state=="in_flight" && in_flight.contains(request_id) {continue;}
                }
                if let Some((ref request_id,ref state,tries))=previous {
                    // Only explicit known terminal failures get a bounded retry.
                    if state!="finished" || tries>=manifest.policy.max_retries as i64 {
                        if state!="finished" {
                            // A request settled as user-cancelled keeps that reason so
                            // no recovery is bought for it; anything else is unknown.
                            let cancelled:bool=c.query_row("SELECT json_extract(accounting,'$.failure')='cancelled' FROM cg2_semantic_requests WHERE id=?1",
                                [request_id],|row|row.get::<_,Option<bool>>(0))?.unwrap_or(false);
                            observation.failure=Some(if cancelled {Failure::Cancelled} else {Failure::UnknownAttempt});
                            save(c,run,&observation)?;
                        }
                        continue;
                    }
                }
                if *stage==Stage::Two && observation.route.is_none() {
                    observation.route=Some(Route{reasons:vec![crate::graph_v2::decision::EscalationReason::MissingEvidence],sample:None,stratum:"provider_failure".into()});
                    save(c,run,&observation)?;
                }
                request.inputs.push(observation.input.clone());
                request.prior.push(if *stage == Stage::Two { observation.one.clone() } else { None });
                request.reasons.push(observation.route.as_ref().map(|r| r.reasons.clone())
                    .unwrap_or_else(|| vec![crate::graph_v2::decision::EscalationReason::MissingEvidence]));
                if !fits(&request)? {
                    request.inputs.pop();
                    request.prior.pop();
                    request.reasons.pop();
                    if !selected.is_empty() { break; }
                    observation.failure = Some(Failure::Budget);
                    observation.decide();
                    save(c,run,&observation)?;
                    continue;
                }
                if let Some((_, _, tries)) = previous { attempt = attempt.max(tries + 1); }
                selected.push(observation);
                if selected.len()==descriptor.max_batch {break;}
            }
            if selected.is_empty() {return Ok(None);}
            let ids:Vec<_>=selected.iter().map(|o|o.input.pair.id.clone()).collect();
            let id=fingerprint(&(run,stage,&ids,attempt));
            request.id = id.clone();
            let bytes = request_size(&request)?;
            // Drex bills its packed request, including provider framing. Use
            // its enforced request limit for this exact adapter's reservation.
            let bytes = if descriptor == &crate::providers::graph_drex::descriptor() {
                crate::providers::graph_drex::INPUT_TOKEN_LIMIT as usize
            } else {
                bytes
            };
            let bytes = if crate::graph_v2::verification::is_luna_diagnostic_routing(&manifest.policy.version)
                && crate::providers::graph_semantic::exact_luna(descriptor)
                || crate::graph_v2::classification::muse_diagnostic_routing(&manifest.policy.version) && crate::providers::graph_app::exact_muse(descriptor)
            {
                descriptor.max_input_bytes
            } else {
                bytes
            };
            let reservation=descriptor.reserve(bytes).ok_or(Failure::Budget)?;
            let tokens=(bytes as u64).saturating_add(descriptor.max_output_tokens as u64);
            let (used,used_tokens,requests):(i64,i64,u32)=c.query_row("SELECT reserved,tokens,requests FROM cg2_semantic_runs WHERE id=?1",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
            if (used as u64).saturating_add(reservation)>manifest.policy.max_cost_microusd || (used_tokens as u64).saturating_add(tokens)>manifest.policy.max_tokens || requests>=manifest.policy.max_requests {
                for mut observation in selected {observation.failure=Some(Failure::Budget);save(c,run,&observation)?;}
                return Ok(None);
            }
            c.execute("INSERT INTO cg2_semantic_requests(id,run_id,stage,state,candidates,permission_generation,reservation,token_reservation,attempt)
                VALUES(?1,?2,?3,'in_flight',?4,?5,?6,?7,?8)",params![id,run,stage.name(),encode(&ids)?,generation,reservation as i64,tokens as i64,attempt])?;
            c.execute("UPDATE cg2_semantic_runs SET reserved=reserved+?2,tokens=tokens+?3,requests=requests+1 WHERE id=?1",params![run,reservation as i64,tokens as i64])?;
            for id in ids {
                c.execute("INSERT INTO cg2_semantic_attempts VALUES(?1,?2,?3,?4)
                    ON CONFLICT(run_id,candidate_id,stage) DO UPDATE SET request_id=excluded.request_id",params![run,id,stage.name(),request.id])?;
            }
            Ok(Some(Work{request,reservation,token_reservation:tokens,permission_generation:generation}))
        })).map_err(JournaledError::flatten)
    }

    pub(crate) fn finish_semantic_work(
        &self,
        run: &str,
        work: &Work,
        descriptor: &Descriptor,
        results: &BTreeMap<String, std::result::Result<Semantic, Failure>>,
        accounting: &Accounting,
    ) -> Result<()> {
        let manifest = self.semantic_manifest(run)?;
        self.journaled_write(|writer| {
            writer.domain(|c| {
                let state: String = c.query_row(
                    "SELECT state FROM cg2_semantic_requests WHERE id=?1",
                    [&work.request.id],
                    |row| row.get(0),
                )?;
                if state != "in_flight" {
                    return Ok(());
                }
                let permitted = permission(c, &manifest.project, descriptor, &work.request.stage)
                    .ok()
                    == Some(work.permission_generation);
                for input in &work.request.inputs {
                    let mut observation = observation(c, run, &input.pair.id)?;
                    let integrity = current(c, input).is_ok();
                    if !permitted || !integrity {
                        observation.failure = Some(if !permitted {
                            Failure::Permission
                        } else {
                            Failure::Stale
                        });
                        observation.effective = None;
                        observation.awaiting_verification = false;
                    } else {
                        let result = if accounting.failure == Some(Failure::CostOverrun) {
                            Err(Failure::CostOverrun)
                        } else {
                            results.get(&input.pair.id).cloned().unwrap_or(Err(Failure::MissingCandidate))
                        };
                        match result {
                            Ok(mut semantic) => {
                                if work.request.stage == Stage::One {
                                    semantic.judgement.confidence.calibrated=manifest.policy.calibration.as_ref().and_then(|c|c.probability(descriptor,semantic.judgement.confidence.self_reported).map(|probability|crate::graph_v2::decision::CalibratedConfidence{probability,calibration_version:c.version.clone()}));
                                    observation.route = Some(route(
                                        &manifest.logical_id,
                                        input,
                                        &semantic,
                                        descriptor,
                                        &manifest.policy,
                                    ));
                                    observation.one = Some(semantic);
                                } else {
                                    observation.two = Some(semantic);
                                }
                                observation.failure = None;
                                observation.decide();
                            }
                            Err(failure) => {
                                observation.failure = Some(failure);
                                observation.decide();
                            }
                        }
                    }
                    save(c, run, &observation)?;
                }
                let final_charge = accounting.charged_microusd.max(if accounting.estimated {
                    work.reservation
                } else {
                    0
                });
                // A larger reported charge is a provider contract violation. Retain
                // it, stop further requests and expose cost_overrun.
                // Extreme totals stay in request telemetry, while the aggregate
                // retains its reservation and the run halts.
                let delta = |actual: u64, reserved: u64| {
                    i64::try_from(i128::from(actual) - i128::from(reserved))
                        .ok().filter(|d| *d < 1_000_000_000_000).unwrap_or(0)
                };
                let tokens = accounting.input_tokens.zip(accounting.output_tokens)
                    .and_then(|(a,b)|a.checked_add(b)).unwrap_or(work.token_reservation);
                c.execute("UPDATE cg2_semantic_runs SET reserved=reserved+?2,tokens=tokens+?3 WHERE id=?1",
                    params![run,delta(final_charge,work.reservation),delta(tokens,work.token_reservation)])?;
                let terminal = if matches!(
                    accounting.failure,
                    Some(Failure::Timeout | Failure::Cancelled | Failure::UnknownAttempt)
                ) || accounting.estimated
                    && matches!(
                        accounting.failure,
                        Some(Failure::Permission | Failure::Stale)
                    ) {
                    "uncertain"
                } else {
                    "finished"
                };
                c.execute(
                    "UPDATE cg2_semantic_requests SET state=?2,accounting=?3 WHERE id=?1",
                    params![work.request.id, terminal, encode(accounting)?],
                )?;
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }

    /// Candidates whose effective classification is a settled positive. Used by
    /// progressive publication to start verification before the run finishes.
    pub(crate) fn settled_positive_candidates(&self, run: &str) -> Result<Vec<String>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut query = c.prepare(
            "SELECT candidate_id FROM cg2_semantic_observations WHERE run_id=?1
             AND json_extract(payload,'$.effective.judgement.verdict.detail.outcome')='relation'
             AND json_extract(payload,'$.failure') IS NULL ORDER BY candidate_id",
        )?;
        let rows = query
            .query_map([run], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Durable, current negative samples for a separate review consumer. Reading
    /// this view never dispatches a provider or changes the accepted decision.
    #[allow(dead_code)]
    pub(crate) fn pending_negative_audits(&self, run: &str) -> Result<Vec<Observation>> {
        Ok(self
            .semantic_report(run)?
            .observations
            .into_iter()
            .filter(Observation::pending_negative_audit)
            .collect())
    }

    pub(crate) fn semantic_report(&self, run: &str) -> Result<RunReport> {
        let manifest = self.semantic_manifest(run)?;
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut query = c.prepare(
            "SELECT payload FROM cg2_semantic_observations WHERE run_id=?1 ORDER BY candidate_id",
        )?;
        let mut observations = query
            .query_map([run], |r| r.get::<_, String>(0))?
            .map(|row| decode::<Observation>(&row?))
            .collect::<Result<Vec<_>>>()?;
        for observation in &mut observations {
            let outstanding: bool = c.query_row(
                "SELECT EXISTS(SELECT 1 FROM cg2_semantic_attempts a
                JOIN cg2_semantic_requests r ON r.id=a.request_id
                WHERE a.run_id=?1 AND a.candidate_id=?2 AND r.state IN ('in_flight','uncertain'))",
                params![run, observation.input.pair.id],
                |row| row.get(0),
            )?;
            if outstanding && observation.effective.is_none() {
                observation.failure = Some(Failure::UnknownAttempt);
            }
            if current(&c, &observation.input).is_err() {
                observation.failure = Some(Failure::Stale);
                observation.effective = None;
                observation.awaiting_verification = false;
            }
            if !observation_permissions(&c, run, &manifest, observation)? {
                observation.failure = Some(Failure::Permission);
                observation.effective = None;
                observation.awaiting_verification = false;
            }
        }
        let (charge, tokens, requests): (i64, i64, u32) = c.query_row(
            "SELECT reserved,tokens,requests FROM cg2_semantic_runs WHERE id=?1",
            [run],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut query=c.prepare("SELECT accounting FROM cg2_semantic_requests WHERE run_id=?1 AND accounting IS NOT NULL ORDER BY id")?;
        let accounting = query
            .query_map([run], |r| r.get::<_, String>(0))?
            .map(|row| decode(&row?))
            .collect::<Result<Vec<Accounting>>>()?;
        let partial = manifest.coverage.incomplete()
            || observations
                .iter()
                .any(|o| o.effective.is_none() || o.failure.is_some())
            || accounting
                .iter()
                .any(|a| a.failure == Some(Failure::CostOverrun));
        Ok(RunReport {
            run_id: run.into(),
            observations,
            coverage: manifest.coverage,
            partial,
            requests,
            budget_charged_microusd: charge as u64,
            reserved_tokens: tokens as u64,
            accounting,
        })
    }
}

#[cfg(test)]
#[path = "graph_v2_classification_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "graph_v2_concurrency_tests.rs"]
mod concurrency_tests;

impl CaptureStore {
    pub(crate) fn defer_semantic_stage(
        &self,
        run: &str,
        stage: &Stage,
        reason: Failure,
    ) -> Result<()> {
        self.journaled_write(|writer| {
            writer.domain(|c| {
                let mut query =
                    c.prepare("SELECT payload FROM cg2_semantic_observations WHERE run_id=?1")?;
                let rows = query
                    .query_map([run], |row| row.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                for row in rows {
                    let mut observation: Observation = decode(&row)?;
                    let pending = pending_for(stage, &observation);
                    if pending && observation.failure != Some(Failure::CostOverrun) {
                        observation.failure = Some(reason);
                        observation.decide();
                        save(c, run, &observation)?;
                    }
                }
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }
}

#[cfg(test)]
impl CaptureStore {
    /// Fixed experimental counterfactuals. The regular P3 routing contract is unchanged.
    pub(crate) fn benchmark_adapt_s1(&self, run: &str, s1_only: bool) -> Result<()> {
        use crate::graph_v2::{
            decision::{EscalationReason, Verdict},
            ontology::Label,
        };
        let manifest = self.semantic_manifest(run)?;
        if !manifest.logical_id.starts_with("quality/") {
            return Err(Failure::Permission.into());
        }
        self.journaled_write(|w| {
            w.domain(|c| {
                let mut statement = c.prepare(
                    "SELECT candidate_id FROM cg2_semantic_observations WHERE run_id=?1",
                )?;
                let ids = statement
                    .query_map([run], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                for id in ids {
                    let mut o = observation(c, run, &id)?;
                    current(c, &o.input)?;
                    if !observation_permissions(c, run, &manifest, &o)? {
                        return Err(Failure::Permission.into());
                    }
                    if o.two.is_some() {
                        return Err(Failure::Stale.into());
                    }
                    if let Some(route) = &mut o.route {
                        route.sample = None;
                        route
                            .reasons
                            .retain(|r| *r != EscalationReason::NegativeAudit);
                    }
                    if s1_only {
                        // Source context for independent verification. The original
                        // S1 judgement and its lack of model citations stay intact.
                        o.effective = o
                            .one
                            .clone()
                            .filter(|s| matches!(s.judgement.verdict, Verdict::Classified(_)));
                        if let Some(s) = &mut o.effective {
                            if matches!(
                                s.judgement.verdict,
                                Verdict::Classified(Label::Relation { .. })
                            ) {
                                s.judgement.evidence = o.input.evidence();
                            }
                        }
                        o.awaiting_verification = o.effective.is_some();
                    } else {
                        o.decide();
                    }
                    save(c, run, &o)?;
                }
                Ok(())
            })
        })
        .map_err(JournaledError::flatten)
    }
}
