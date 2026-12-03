//! Native P4 integration. Included only in tests while semantic verification is unqualified.
use super::capture_store::{now_rfc3339, CaptureStore, StoreError};
use super::graph_v2_classification::{
    current, decode, encode, observation, observation_permissions, Error, Manifest, Result,
};
use super::journal::JournaledError;
use super::project_store::open_project_in;
use crate::graph_v2::{
    classification::{fingerprint, Descriptor, Failure, Observation},
    decision::{Evidence, Verdict},
    ontology::{Direction, Label, RelationKind},
    project::ExecutionMode,
    verification::*,
    ONTOLOGY_VERSION,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edge {
    pub id: String,
    pub version: i64,
    pub run: String,
    pub observation: Observation,
    pub kind: RelationKind,
    pub direction: Direction,
    pub status: Status,
    pub origin: Origin,
    pub decision_origin: Origin,
    pub reason: Reason,
    pub evidence: Vec<Evidence>,
    pub assessment: Option<Assessment>,
    pub verifier: Option<Descriptor>,
    pub policy: String,
    pub evidence_signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Edge {
    pub(super) fn trusted_verified(&self) -> bool {
        self.status == Status::Verified
            && (self.origin == Origin::User
                || self.policy == POLICY
                || self.policy == crate::graph_v2::verification::LEGACY_POLICY
                || self.policy == "cg2.evidence.10")
    }

    pub fn endpoints(&self) -> (&str, &str) {
        let input = &self.observation.input;
        self.kind
            .endpoints(
                self.direction,
                &input.a.snapshot.key.object.0,
                &input.b.snapshot.key.object.0,
            )
            .expect("validated relation direction")
    }
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub status: Status,
    pub reason: Reason,
    pub observation: Observation,
    pub edge: Option<Edge>,
    pub partial: bool,
}
impl Outcome {
    fn new(observation: Observation, status: Status, reason: Reason, edge: Option<Edge>) -> Self {
        let partial = observation.input.coverage.incomplete()
            || matches!(
                status,
                Status::Deferred | Status::Stale | Status::Suggested | Status::ReviewRequired
            );
        Self {
            status,
            reason,
            observation,
            edge,
            partial,
        }
    }
    fn edge(edge: Edge) -> Self {
        Self::new(
            edge.observation.clone(),
            edge.status,
            edge.reason,
            Some(edge),
        )
    }
}

#[derive(Clone, Copy)]
// The variants are the persisted review decisions.
#[allow(clippy::enum_variant_names)]
pub enum Review {
    Confirm,
    Reject,
    Correct(RelationKind, Direction),
    RequestReview,
    Supersede,
}

#[derive(Serialize, Deserialize)]
pub struct Reservation {
    pub descriptor: Descriptor,
    pub permission_generation: i64,
    pub observed_edge_version: Option<i64>,
    pub request_fingerprint: String,
    pub retry_number: u32,
}

#[derive(Serialize)]
pub struct AttemptDiagnostic {
    pub id: String,
    pub state: String,
    pub reserved_cost: i64,
    pub reserved_tokens: i64,
    pub reservation: Reservation,
    pub usage: Option<Usage>,
}

#[derive(Serialize, Deserialize)]
pub struct Usage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cost_microusd: u64,
    cost_basis: String,
    failure: Option<Failure>,
}
type Fence<'a> = dyn Fn(&Connection) -> Result<bool> + Sync + 'a;

struct Work {
    request: Request,
    manifest: Manifest,
    permission_generation: i64,
    expected_version: Option<i64>,
    reserved_tokens: u64,
    reserved_cost: u64,
    edge: Edge,
}
enum Admission {
    Complete(Box<Outcome>),
    Work(Box<Work>),
}
pub(super) fn load_edge(c: &Connection, id: &str) -> Result<Option<Edge>> {
    let raw: Option<String> = c
        .query_row(
            "SELECT payload FROM cg2_claim_relations WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|raw| decode(&raw)).transpose()
}
fn manifest(c: &Connection, run: &str) -> Result<Manifest> {
    let raw: String = c.query_row(
        "SELECT manifest FROM cg2_semantic_runs WHERE id=?1",
        [run],
        |r| r.get(0),
    )?;
    decode(&raw)
}
fn pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}
fn objects(observation: &Observation) -> (&str, &str) {
    pair(
        &observation.input.a.snapshot.key.object.0,
        &observation.input.b.snapshot.key.object.0,
    )
}
fn revisions(observation: &Observation) -> (&str, &str) {
    let input = &observation.input;
    let a = &input.a.snapshot.key;
    let b = &input.b.snapshot.key;
    if a.object < b.object {
        (&a.revision.0, &b.revision.0)
    } else {
        (&b.revision.0, &a.revision.0)
    }
}
fn rejected(c: &Connection, project: &str, id: &str, observation: &Observation) -> Result<bool> {
    let (low, high) = objects(observation);
    let (rev_low, rev_high) = revisions(observation);
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM cg2_relation_rejections WHERE project_id=?1
         AND object_low=?2 AND object_high=?3 AND (relation_id=?4
         OR json_extract(decision,'$.revisions[0]')<>?5 OR json_extract(decision,'$.revisions[1]')<>?6))",
        params![project,low,high,id,rev_low,rev_high],|r|r.get(0))?)
}

fn permission(c: &Connection, project: &str, descriptor: &Descriptor) -> Result<Option<i64>> {
    if descriptor.mode == ExecutionMode::Local {
        return Ok(Some(0));
    }
    Ok(c.query_row("SELECT generation FROM cg2_verification_permissions WHERE project_id=?1 AND provider=?2 AND enabled=1",
        params![project,descriptor.provider],|r|r.get(0)).optional()?)
}
pub(super) fn persist(c: &Connection, edge: &mut Edge, expected: Option<i64>) -> Result<()> {
    if load_edge(c, &edge.id)?.as_ref().map(|e| e.version) != expected {
        return Err(Failure::Stale.into());
    }
    edge.version = expected.unwrap_or(0) + 1;
    edge.updated_at = now_rfc3339()?;
    let (low, high) = objects(&edge.observation);
    let payload = encode(edge)?;
    if let Some(version) = expected {
        if c.execute(
            "UPDATE cg2_claim_relations SET version=?2,payload=?3 WHERE id=?1 AND version=?4",
            params![edge.id, edge.version, payload, version],
        )? != 1
        {
            return Err(Failure::Stale.into());
        }
    } else {
        c.execute(
            "INSERT INTO cg2_claim_relations VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                edge.id,
                edge.observation.input.a.snapshot.key.project.0,
                low,
                high,
                edge.version,
                payload
            ],
        )?;
    }
    c.execute(
        "INSERT INTO cg2_relation_history VALUES(?1,?2,?3)",
        params![edge.id, edge.version, payload],
    )?;
    Ok(())
}

impl CaptureStore {
    pub fn set_verifier_permission(
        &self,
        project: &str,
        provider: &str,
        enabled: bool,
    ) -> Result<()> {
        if provider.trim().is_empty() || provider.len() > 160 {
            return Err(Failure::Malformed.into());
        }
        self.journaled_write(|w| w.domain(|c| {
            open_project_in(c,project)?;
            c.execute("INSERT INTO cg2_verification_permissions VALUES(?1,?2,?3,1)
                ON CONFLICT(project_id,provider) DO UPDATE SET enabled=excluded.enabled,generation=generation+1",
                params![project,provider,enabled])?;
            Ok(())
        })).map_err(JournaledError::flatten)
    }

    fn admit(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
    ) -> Result<Admission> {
        self.admit_fenced(run, candidate, verifier, &|_| Ok(true), POLICY)
    }

    /// Shared evolution work retains an already finished current assessment
    /// under its original policy. A verifier-version change alone must not
    /// dispatch paid P4 again or rewrite diagnostic history. Explicit native
    /// verification remains available for separately requested revalidation.
    // Discovery refresh reuses a completed assessment under its original policy.
    // Explicit verify_relation still performs a separately requested re-verification.
    pub(super) fn retained_evolution_assessment(
        &self,
        run: &str,
        candidate: &str,
        fence: &Fence<'_>,
    ) -> Result<Option<Outcome>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        if !fence(&c)? {
            return Err(Failure::Stale.into());
        }
        let manifest = manifest(&c, run)?;
        let observed = observation(&c, run, candidate)?;
        if current(&c, &observed.input).is_err()
            || !observation_permissions(&c, run, &manifest, &observed)?
        {
            return Ok(None);
        }
        let finished:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cg2_verification_attempts WHERE run_id=?1 AND candidate_id=?2 AND state='finished')",params![run,candidate],|r|r.get(0))?;
        if !finished {
            return Ok(None);
        }
        let claims = pair(&observed.input.a.claim.id.0, &observed.input.b.claim.id.0);
        let id = fingerprint(&(&manifest.project, claims, ONTOLOGY_VERSION));
        let Some(edge) = load_edge(&c, &id)? else {
            return Ok(None);
        };
        if edge.run != run
            || edge.observation.input.pair.id != candidate
            || current(&c, &edge.observation.input).is_err()
            || matches!(edge.status, Status::Stale | Status::Superseded)
        {
            return Ok(None);
        }
        // The separately gated legacy wire-budget recovery must reach admission
        // under the new descriptor. Other completed diagnostic outcomes remain
        // historical; pending/unknown attempts still fence admission itself.
        if edge.status == Status::Deferred
            && edge.reason == Reason::Budget
            && edge.verifier.as_ref().is_some_and(|v| {
                v.capability_version == crate::providers::graph_app::LEGACY_LUNA_VERIFIER
            })
        {
            return Ok(None);
        }
        if edge.status == Status::Deferred
            && edge.reason == Reason::InvalidSchema
            && edge.verifier.as_ref().is_some_and(|v| {
                v.capability_version == crate::providers::graph_app::PREVIOUS_MUSE_VERIFIER
            })
        {
            return Ok(None);
        }
        Ok(Some(Outcome::edge(edge)))
    }

    fn admit_fenced(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
        fence: &Fence<'_>,
        policy: &'static str,
    ) -> Result<Admission> {
        self.journaled_write(|writer|writer.domain(|c| {
            let manifest = manifest(c,run)?;
            let observation = observation(c,run,candidate)?;
            let outcome = |status, reason| Ok(Admission::Complete(Box::new(Outcome::new(observation.clone(),status,reason,None))));
            if (policy == LUNA_DIAGNOSTIC_POLICY) != is_luna_diagnostic_routing(&manifest.policy.version)
                || (policy == MUSE_DIAGNOSTIC_POLICY) != crate::graph_v2::classification::muse_diagnostic_routing(&manifest.policy.version) {
                return outcome(Status::Deferred,Reason::PolicyChanged);
            }
            if !fence(c)? { return outcome(Status::Stale,Reason::Stale); }
            if current(c,&observation.input).is_err() { return outcome(Status::Stale,Reason::Stale); }
            if !observation_permissions(c,run,&manifest,&observation)? { return outcome(Status::Deferred,Reason::Permission); }
            if observation.negative_requires_dependency_review() {
                return outcome(Status::Deferred,Reason::DependencyReviewRequired);
            }
            if !observation.awaiting_verification || observation.failure.is_some() {
                return outcome(Status::Deferred,Reason::PendingClassification);
            }
            let Some((kind,direction,evidence))=proposal(&observation) else {
                return if observation.effective.as_ref().is_some_and(|s|s.judgement.verdict==Verdict::Classified(Label::NO_RELATION)) {
                    outcome(Status::Rejected,Reason::NoRelation)
                } else { outcome(Status::Deferred,Reason::PendingClassification) };
            };
            let input=&observation.input;
            let claims=pair(&input.a.claim.id.0,&input.b.claim.id.0);
            let id=fingerprint(&(&manifest.project,claims,ONTOLOGY_VERSION));
            let prior=load_edge(c,&id)?;
            let expected=prior.as_ref().map(|edge|edge.version);
            if let Some(edge)=&prior {
                if edge.origin==Origin::User || edge.trusted_verified() || matches!(edge.status,Status::ReviewRequired|Status::Superseded) {
                    if current(c,&edge.observation.input).is_err() {
                        return outcome(Status::Stale,Reason::Stale);
                    }
                    return Ok(Admission::Complete(Box::new(Outcome::edge(edge.clone()))));
                }
                if edge.status==Status::Suggested && (edge.kind!=kind || edge.endpoints()!=kind.endpoints(direction,&input.a.snapshot.key.object.0,&input.b.snapshot.key.object.0).map_err(|_|Failure::Malformed)?) {
                    return outcome(Status::ReviewRequired,Reason::ExistingPrimary);
                }
            }
            let rejected=rejected(c,&manifest.project,&id,&observation)?;
            let outstanding:bool=c.query_row(
                "SELECT EXISTS(SELECT 1 FROM cg2_verification_attempts WHERE run_id=?1 AND candidate_id=?2 AND state IN ('pending','uncertain'))",
                params![run,candidate],|r|r.get(0))?;
            if outstanding { return outcome(Status::Deferred,Reason::UnknownAttempt); }
            let mut edge=Edge{
                id, version:0, run:run.into(), observation:observation.clone(), kind,direction,
                status:Status::Deferred,origin:Origin::Model,decision_origin:Origin::Model,reason:Reason::ProviderUnavailable,
                evidence_signature:fingerprint(&(claims,&input.a.publication,&input.b.publication,&evidence)),
                evidence, assessment:None, verifier:None, policy:policy.into(),superseded_by:None,
                created_at:match &prior {Some(edge)=>edge.created_at.clone(),None=>now_rfc3339()?},
                updated_at:String::new(),
            };
            let valid_proposal = observation.direct_drex_positive() || grounding(&observation,&edge.evidence);
            let mut record = |status, reason| {
                edge.status=status;
                edge.reason=reason;
                if prior.as_ref().is_some_and(|previous| previous.status==status && previous.reason==reason
                    && previous.run==run && previous.policy==policy && previous.evidence_signature==edge.evidence_signature) {
                    return Ok(Admission::Complete(Box::new(Outcome::edge(prior.clone().unwrap()))));
                }
                persist(c,&mut edge,expected)?;
                Ok(Admission::Complete(Box::new(Outcome::edge(edge.clone()))))
            };
            if !valid_proposal {
                return record(Status::Rejected,Reason::InvalidEvidence);
            }
            if rejected {
                return record(Status::ReviewRequired,Reason::PriorHumanRejection);
            }
            if let Some(reason)=applicability_block(&observation,kind,direction) {
                return record(Status::Rejected,reason);
            }
            let Some(verifier)=verifier.filter(|v|v.qualified_for(policy)) else {
                return record(Status::Deferred,Reason::ProviderUnavailable);
            };
            let descriptor=verifier.descriptor();
            let same_identity = |d: &Descriptor| d.provider == descriptor.provider
                && (d.model == descriptor.model || (d.revision.is_some() && d.revision == descriptor.revision));
            let exact_luna = crate::providers::graph_semantic::exact_luna;
            let allowed = match policy {
                POLICY => !same_identity(&manifest.one) && !same_identity(&manifest.two),
                LUNA_DIAGNOSTIC_POLICY => manifest.one == crate::providers::graph_drex::descriptor()
                    && exact_luna(&manifest.two) && exact_luna(descriptor),
                MUSE_DIAGNOSTIC_POLICY => manifest.one == crate::providers::graph_drex::descriptor()
                    && crate::providers::graph_app::exact_muse(&manifest.two)
                    && crate::providers::graph_app::exact_muse(descriptor),
                _ => false,
            };
            if !descriptor.valid() || !allowed {
                return record(Status::Deferred,Reason::ProviderUnavailable);
            }
            let Some(permission_generation)=permission(c,&manifest.project,descriptor)? else {
                return record(Status::Deferred,Reason::Permission);
            };
            let mut number=0;
            let base=fingerprint(&(run,candidate,descriptor,policy));
            loop {
                let attempt=fingerprint(&(&base,number));
                let state:Option<String>=c.query_row("SELECT state FROM cg2_verification_attempts WHERE id=?1",[&attempt],|r|r.get(0)).optional()?;
                match state.as_deref() {
                    Some("pending"|"uncertain") => return outcome(Status::Deferred,Reason::UnknownAttempt),
                    Some("retryable") if number<manifest.policy.max_retries => { number+=1; }
                    Some(_) => return Ok(Admission::Complete(Box::new(prior.map(Outcome::edge).unwrap_or_else(||
                        Outcome::new(observation.clone(),Status::Deferred,Reason::ProviderUnavailable,None))))),
                    None => {
                        let request=Request{attempt,policy,rubric:rubric(kind),observation:observation.clone()};
                        let bytes=encode(&request)?.len()+SYSTEM_INSTRUCTIONS.len()+4096;
                        // The diagnostic verifier can make two independently
                        // counted calls. Its descriptor covers their combined caps.
                        let input_bound = if diagnostic_policy(policy) {
                            descriptor.max_input_bytes
                        } else {
                            bytes
                        };
                        let cost=descriptor.reserve(input_bound).ok_or(Failure::Budget)?;
                        let tokens=input_bound as u64+u64::from(descriptor.max_output_tokens);
                        let (used, used_tokens, calls,blocked):(i64,i64,u32,bool)=c.query_row(
                            "SELECT reserved,tokens,requests,
                             EXISTS(SELECT 1 FROM cg2_semantic_requests WHERE run_id=?1 AND json_extract(accounting,'$.failure')='cost_overrun')
                             OR EXISTS(SELECT 1 FROM cg2_verification_attempts WHERE run_id=?1 AND state='overrun')
                             FROM cg2_semantic_runs WHERE id=?1",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
                        if blocked || (policy != MUSE_DIAGNOSTIC_POLICY && bytes>descriptor.max_input_bytes) || (used as u64).saturating_add(cost)>manifest.policy.max_cost_microusd
                            || (used_tokens as u64).saturating_add(tokens)>manifest.policy.max_tokens || calls>=manifest.policy.max_requests {
                            return record(Status::Deferred,Reason::Budget);
                        }
                        c.execute("INSERT INTO cg2_verification_attempts VALUES(?1,?2,?3,?4,'pending',?5,?6,?7,NULL)",
                            params![request.attempt,run,candidate,descriptor.provider,cost as i64,tokens as i64,
                            encode(&Reservation{
                                descriptor:descriptor.clone(),permission_generation,observed_edge_version:expected,
                                request_fingerprint:fingerprint(&request),retry_number:number,
                            })?])?;
                        c.execute("UPDATE cg2_semantic_runs SET reserved=reserved+?2,tokens=tokens+?3,requests=requests+1 WHERE id=?1",
                            params![run,cost as i64,tokens as i64])?;
                        edge.verifier=Some(descriptor.clone());
                        return Ok(Admission::Work(Box::new(Work{request,manifest,permission_generation,expected_version:expected,reserved_tokens:tokens,reserved_cost:cost,edge})));
                    }
                }
            }
        })).map_err(JournaledError::flatten)
    }
}

fn guard(c: &Connection, work: &Work, descriptor: &Descriptor) -> Result<Option<Reason>> {
    let fresh = observation(c, &work.edge.run, &work.request.observation.input.pair.id)?;
    if current(c, &fresh.input).is_err()
        || fingerprint(&fresh) != fingerprint(&work.request.observation)
        || load_edge(c, &work.edge.id)?
            .as_ref()
            .map(|edge| edge.version)
            != work.expected_version
    {
        return Ok(Some(Reason::Stale));
    }
    if !observation_permissions(c, &work.edge.run, &work.manifest, &fresh)?
        || permission(c, &work.manifest.project, descriptor)? != Some(work.permission_generation)
    {
        return Ok(Some(Reason::Permission));
    }
    // A concurrent rejection on another claim pair also blocks automatic admission.
    Ok(rejected(c, &work.manifest.project, &work.edge.id, &fresh)?
        .then_some(Reason::PriorHumanRejection))
}

impl CaptureStore {
    pub async fn verify_relation(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
        stop: &AtomicBool,
    ) -> Result<Outcome> {
        self.verify_relation_fenced(run, candidate, verifier, stop, &|_| Ok(true))
            .await
    }

    pub(super) async fn verify_relation_fenced(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
        stop: &AtomicBool,
        fence: &Fence<'_>,
    ) -> Result<Outcome> {
        let mut outcome = self
            .verify_relation_inner(run, candidate, verifier, stop, fence, POLICY)
            .await?;
        outcome.partial |= self.semantic_report(run)?.partial;
        Ok(outcome)
    }

    pub(super) async fn verify_evolution_relation(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
        stop: &AtomicBool,
        fence: &Fence<'_>,
        diagnostic: bool,
    ) -> Result<Outcome> {
        if !diagnostic {
            return self
                .verify_relation_fenced(run, candidate, verifier, stop, fence)
                .await;
        }
        let outcome = self
            .verify_relation_inner(
                run,
                candidate,
                verifier,
                stop,
                fence,
                if crate::graph_v2::classification::muse_diagnostic_routing(
                    &self.semantic_manifest(run)?.policy.version,
                ) {
                    MUSE_DIAGNOSTIC_POLICY
                } else {
                    LUNA_DIAGNOSTIC_POLICY
                },
            )
            .await?;
        // The run-level partial flag is folded in once per job by the caller
        // (`run_evolution`), from a report taken after every verification. A
        // full report per candidate made each job O(N^2) in native work.
        Ok(outcome)
    }

    #[cfg(all(test, unix))]
    pub(crate) async fn verify_relation_luna_diagnostic(
        &self,
        run: &str,
        candidate: &str,
        verifier: &dyn Verifier,
        stop: &AtomicBool,
    ) -> Result<Outcome> {
        let mut outcome = self
            .verify_relation_inner(
                run,
                candidate,
                Some(verifier),
                stop,
                &|_| Ok(true),
                LUNA_DIAGNOSTIC_POLICY,
            )
            .await?;
        outcome.partial |= self.semantic_report(run)?.partial;
        Ok(outcome)
    }

    async fn verify_relation_inner(
        &self,
        run: &str,
        candidate: &str,
        verifier: Option<&dyn Verifier>,
        stop: &AtomicBool,
        fence: &Fence<'_>,
        policy: &'static str,
    ) -> Result<Outcome> {
        if stop.load(Ordering::Relaxed) {
            let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
            return Ok(Outcome::new(
                observation(&c, run, candidate)?,
                Status::Deferred,
                Reason::Cancelled,
                None,
            ));
        }
        let mut work = match self.admit_fenced(run, candidate, verifier, fence, policy)? {
            Admission::Complete(outcome) => return Ok(*outcome),
            Admission::Work(work) => *work,
        };
        let verifier = verifier.expect("admission only reserves with verifier");
        let descriptor = work
            .edge
            .verifier
            .clone()
            .expect("reservation records verifier");
        let mut future = verifier.assess(&work.request);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(65);
        let response = loop {
            let invalid = {
                let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
                if fence(&c)? {
                    guard(&c, &work, &descriptor)?
                } else {
                    Some(Reason::Stale)
                }
            };
            let failure = match invalid {
                Some(Reason::Stale) => Some(Failure::Stale),
                Some(_) => Some(Failure::Permission),
                None if stop.load(Ordering::Relaxed) => Some(Failure::Cancelled),
                None if tokio::time::Instant::now() >= deadline => Some(Failure::Timeout),
                _ => None,
            };
            if let Some(reason) = failure {
                break Err(crate::graph_v2::classification::ProviderFailure {
                    reason,
                    input_tokens: None,
                    output_tokens: None,
                });
            }
            if let Ok(response) = tokio::time::timeout(Duration::from_millis(50), &mut future).await
            {
                break response;
            }
        };
        drop(future);
        let (mut assessment, input, output, failure) = match response {
            Ok(completion) => {
                let exact = descriptor.revision.as_deref().unwrap_or(&descriptor.model);
                let answer = if completion.reported_model == exact {
                    assess(&work.request, &completion.bytes)
                } else {
                    Err(Reason::ModelMismatch)
                };
                (
                    answer,
                    completion.input_tokens,
                    completion.output_tokens,
                    None,
                )
            }
            Err(error) => (
                Err(match error.reason {
                    Failure::Timeout => Reason::Timeout,
                    Failure::Cancelled => Reason::Cancelled,
                    Failure::UnknownAttempt => Reason::UnknownAttempt,
                    Failure::Budget => Reason::Budget,
                    Failure::Permission => Reason::Permission,
                    Failure::Stale => Reason::Stale,
                    Failure::Refused => Reason::ProviderRefused,
                    Failure::Truncated => Reason::Truncated,
                    Failure::InvalidJson => Reason::InvalidJson,
                    Failure::InvalidSchema => Reason::InvalidSchema,
                    Failure::InvalidCitation => Reason::InvalidCitation,
                    Failure::CitationRoleMismatch => Reason::CitationRoleMismatch,
                    Failure::CitationSourceMismatch => Reason::CitationSourceMismatch,
                    Failure::InvalidSpan => Reason::InvalidSpan,
                    Failure::MissingEvidence => Reason::MissingEvidence,
                    Failure::InvalidAssessment | Failure::Malformed => Reason::InvalidResponse,
                    Failure::ModelMismatch => Reason::ModelMismatch,
                    _ => Reason::ProviderUnavailable,
                }),
                error.input_tokens,
                error.output_tokens,
                Some(error.reason),
            ),
        };
        let measured = input.zip(output);
        let tokens = measured
            .map(|(i, o)| i.saturating_add(o))
            .unwrap_or(work.reserved_tokens);
        let cost = measured
            .map(|(i, o)| {
                let total = u128::from(i) * u128::from(descriptor.input_microusd_per_million)
                    + u128::from(o) * u128::from(descriptor.output_microusd_per_million);
                u64::try_from(total.div_ceil(1_000_000)).unwrap_or(u64::MAX)
            })
            .unwrap_or(work.reserved_cost);
        let overrun = tokens > work.reserved_tokens
            || cost > work.reserved_cost
            || input.is_some_and(|i| i > work.reserved_tokens)
            || output.is_some_and(|o| o > u64::from(descriptor.max_output_tokens));
        let usage = Usage {
            input_tokens: input,
            output_tokens: output,
            cost_microusd: cost,
            cost_basis: if measured.is_some() {
                "configured_rate_reported_tokens"
            } else {
                "reserved_unknown_usage"
            }
            .into(),
            failure,
        };
        self.journaled_write(|writer|writer.domain(|c| {
            let invalid=if fence(c)? {guard(c,&work,&descriptor)?}else{Some(Reason::Stale)};
            let uncertain=matches!(failure,Some(Failure::Timeout|Failure::UnknownAttempt|Failure::Cancelled|Failure::Stale|Failure::Permission));
            let state=if overrun {"overrun"} else if uncertain {"uncertain"} else if invalid.is_none() && (failure==Some(Failure::Unavailable) || matches!(assessment,Err(Reason::InvalidResponse))) {"retryable"} else {"finished"};
            if c.execute("UPDATE cg2_verification_attempts SET state=?2,accounting=?3 WHERE id=?1 AND state='pending'",
                params![work.request.attempt,state,encode(&usage)?])?!=1 {
                return Err(Failure::Stale.into());
            }
            // Retain reservation on extreme telemetry, flag overrun and freeze further work.
            let delta=|actual:u64,reserved:u64| i64::try_from(i128::from(actual)-i128::from(reserved)).ok().filter(|d| *d<1_000_000_000_000).unwrap_or(0);
            c.execute("UPDATE cg2_semantic_runs SET reserved=reserved+?2,tokens=tokens+?3 WHERE id=?1",
                params![run,delta(cost,work.reserved_cost),delta(tokens,work.reserved_tokens)])?;
            if let Some(reason)=invalid {
                let status=if reason==Reason::Stale {Status::Stale}else{Status::Deferred};
                return Ok(Outcome::new(work.request.observation.clone(),status,reason,None));
            }
            if overrun { assessment=Err(Reason::CostOverrun); }
            if stop.load(Ordering::Relaxed) { assessment=Err(Reason::Cancelled); }
            match assessment.clone() {
                Ok((status,answer))=>{
                    // The application keeps the evidence for inspection, but
                    // never writes a diagnostic acceptance as a verified edge.
                    let diagnostic = crate::graph_v2::classification::app_diagnostic_routing(&work.request.observation.input.policy_version);
                    work.edge.status=if diagnostic && status==Status::Verified { Status::Suggested } else { status };
                    work.edge.reason=answer.reason;
                    if status==Status::Verified { work.edge.evidence=answer.evidence.clone(); }
                    work.edge.assessment=Some(answer);
                }
                Err(reason)=>{
                    work.edge.status=Status::Deferred;
                    work.edge.reason=if reason==Reason::InvalidEvidence {Reason::InvalidCitation}else{reason};
                }
            }
            persist(c,&mut work.edge,work.expected_version)?;
            Ok(Outcome::edge(work.edge.clone()))
        })).map_err(JournaledError::flatten)
    }

    pub fn review_claim_relation(
        &self,
        project: &str,
        id: &str,
        version: i64,
        review: Review,
    ) -> Result<Edge> {
        self.journaled_write(|writer|writer.domain(|c| {
            let mut edge=load_edge(c,id)?.ok_or(Failure::InvalidSource)?;
            if edge.version!=version || edge.observation.input.a.snapshot.key.project.0!=project { return Err(Failure::Stale.into()); }
            let valid=current(c,&edge.observation.input).is_ok();
            edge.decision_origin=Origin::User;
            match review {
                Review::Confirm|Review::Correct(..) if valid && matches!(edge.status,Status::Suggested|Status::ReviewRequired|Status::Verified|Status::Rejected) => {
                    if !grounding(&edge.observation,&edge.evidence) { return Err(Failure::InvalidSource.into()); }
                    if let Review::Correct(kind,direction)=review {
                        let input=&edge.observation.input;
                        kind.endpoints(direction,&input.a.snapshot.key.object.0,&input.b.snapshot.key.object.0).map_err(|_|Failure::Malformed)?;
                        edge.kind=kind;
                        edge.direction=direction;
                        edge.reason=Reason::UserCorrected;
                        edge.assessment=None;
                    } else { edge.reason=Reason::UserConfirmed; }
                    edge.status=Status::Verified;
                    edge.origin=Origin::User;
                    c.execute("DELETE FROM cg2_relation_rejections WHERE relation_id=?1",[id])?;
                }
                Review::Reject if !matches!(edge.status,Status::Superseded|Status::Stale) => {
                    edge.status=Status::Rejected;edge.origin=Origin::User;edge.reason=Reason::UserRejected;
                    let(low,high)=objects(&edge.observation);
                    c.execute("INSERT INTO cg2_relation_rejections VALUES(?1,?2,?3,?4,?5) ON CONFLICT(relation_id) DO UPDATE SET decision=excluded.decision",
                        params![id,project,low,high,encode(&serde_json::json!({"evidence":edge.evidence_signature,"ontology":ONTOLOGY_VERSION,"revisions":revisions(&edge.observation)}))?])?;
                }
                Review::RequestReview if valid && edge.status==Status::Verified => {
                    edge.status=Status::ReviewRequired;
                    edge.reason=Reason::ReviewRequested;
                }
                Review::Supersede if !valid && matches!(edge.status,Status::Verified|Status::Stale|Status::ReviewRequired) => {
                    edge.status=Status::Superseded;
                    edge.reason=Reason::Stale;
                }
                _=>return Err(Failure::Stale.into()),
            }
            persist(c,&mut edge,Some(version))?;
            Ok(edge)
        })).map_err(JournaledError::flatten)
    }

    pub fn verification_attempts(
        &self,
        project: &str,
        run: &str,
        candidate: &str,
    ) -> Result<Vec<AttemptDiagnostic>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut statement = c.prepare(
            "SELECT a.id,a.state,a.reserved_cost,a.reserved_tokens,a.payload,a.accounting
            FROM cg2_verification_attempts a JOIN cg2_semantic_runs r ON r.id=a.run_id
            WHERE r.project_id=?1 AND a.run_id=?2 AND a.candidate_id=?3
            ORDER BY json_extract(a.payload,'$.retry_number'),a.id",
        )?;
        let rows = statement.query_map(params![project, run, candidate], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        rows.map(|row| {
            let (id, state, reserved_cost, reserved_tokens, payload, accounting) = row?;
            Ok(AttemptDiagnostic {
                id,
                state,
                reserved_cost,
                reserved_tokens,
                reservation: decode(&payload)?,
                usage: accounting.map(|raw| decode(&raw)).transpose()?,
            })
        })
        .collect()
    }

    pub fn claim_relation_history(&self, project: &str, id: &str) -> Result<Vec<Edge>> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut s=c.prepare("SELECT h.payload FROM cg2_relation_history h JOIN cg2_claim_relations e ON e.id=h.relation_id
            WHERE e.project_id=?1 AND h.relation_id=?2 ORDER BY h.version")?;
        let rows = s.query_map(params![project, id], |r| r.get::<_, String>(0))?;
        rows.map(|r| decode(&r?)).collect()
    }

    pub fn claim_relation_groups(
        &self,
        project: &str,
        after: &str,
        limit: u32,
    ) -> Result<RelationPage> {
        self.relation_groups(project, after, limit, false)
    }

    #[cfg(unix)]
    pub(crate) fn diagnostic_relation_groups(
        &self,
        project: &str,
        limit: u32,
    ) -> Result<RelationPage> {
        self.relation_groups(project, "", limit, true)
    }

    fn relation_groups(
        &self,
        project: &str,
        after: &str,
        limit: u32,
        diagnostic: bool,
    ) -> Result<RelationPage> {
        let c = self.connection.lock().map_err(|_| StoreError::Poisoned)?;
        let mut s=c.prepare("SELECT payload FROM cg2_claim_relations WHERE project_id=?1 AND id>?2 ORDER BY id LIMIT ?3")?;
        let limit = limit.clamp(1, 128) as usize;
        let mut rows = s
            .query_map(params![project, after, (limit + 1) as i64], |r| {
                r.get::<_, String>(0)
            })?
            .map(|r| decode::<Edge>(&r?))
            .collect::<Result<Vec<_>>>()?;
        let next = if rows.len() > limit {
            rows.pop();
            rows.last().map(|edge| edge.id.clone())
        } else {
            None
        };
        let mut groups = BTreeMap::new();
        for mut edge in rows {
            if !matches!(
                edge.status,
                Status::Rejected | Status::Superseded | Status::Stale
            ) && !(edge.status == Status::ReviewRequired
                && edge.origin == Origin::User
                && edge.reason == Reason::Stale)
                && current(&c, &edge.observation.input).is_err()
            {
                edge.status = Status::Stale;
                edge.reason = Reason::Stale;
            }
            if edge.status == Status::Verified
                && !edge.trusted_verified()
                && !(diagnostic && diagnostic_policy(&edge.policy))
            {
                edge.status = Status::ReviewRequired;
                edge.reason = Reason::PolicyChanged;
            }
            let (a, b) = objects(&edge.observation);
            groups
                .entry((a.to_owned(), b.to_owned()))
                .or_insert_with(Vec::new)
                .push(edge);
        }
        Ok(RelationPage {
            groups: groups
                .into_iter()
                .map(|((a, b), edges)| RelationGroup { a, b, edges })
                .collect(),
            next,
        })
    }

    pub fn mark_claim_relation_stale(&self, project: &str, id: &str, version: i64) -> Result<Edge> {
        self.journaled_write(|writer| {
            writer.domain(|c| {
                let mut edge = load_edge(c, id)?.ok_or(Failure::InvalidSource)?;
                if edge.version != version
                    || edge.observation.input.a.snapshot.key.project.0 != project
                    || current(c, &edge.observation.input).is_ok()
                    || matches!(
                        edge.status,
                        Status::Stale | Status::Superseded | Status::Rejected
                    )
                {
                    return Err(Failure::Stale.into());
                }
                edge.status = Status::Stale;
                edge.reason = Reason::Stale;
                edge.decision_origin = Origin::System;
                persist(c, &mut edge, Some(version))?;
                Ok(edge)
            })
        })
        .map_err(JournaledError::flatten)
    }
}

#[derive(Serialize)]
pub struct RelationGroup {
    pub a: String,
    pub b: String,
    pub edges: Vec<Edge>,
}
#[derive(Serialize)]
pub struct RelationPage {
    pub groups: Vec<RelationGroup>,
    pub next: Option<String>,
}

#[cfg(test)]
#[path = "graph_v2_verification_tests.rs"]
pub(super) mod tests;
